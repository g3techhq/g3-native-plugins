import Foundation
import AuthenticationServices
import CryptoKit
import UIKit

@objc(AuthPlugin)
public class AuthPlugin: NSObject {
    // Main-thread only: UIKit presents and owns them.
    private var coordinator: AppleSignInCoordinator?
    private var controller: ASAuthorizationController?
    private var webSession: ASWebAuthenticationSession?
    private var webAnchor: WebAuthenticationAnchor?

    // Read and written from the Rust caller's thread and the main thread, so
    // only under `lock`, as the in-app purchases plugin does.
    private let lock = NSLock()
    private var pendingResult: String?
    private var isAwaiting = false

    @objc
    public func startAppleAuthFromRust(_ requestJson: String) -> String? {
        guard let data = requestJson.data(using: .utf8),
              let request = try? JSONDecoder().decode(AppleAuthRequest.self, from: data),
              !request.state.isEmpty,
              !request.nonce.isEmpty else {
            setPendingResult(nil)
            return nil
        }

        // Awaiting from this call on, not from when the main queue gets to
        // it: Rust polls right after this returns, and an "idle" answer then
        // reads as a cancelled sign-in while the sheet is still opening. The
        // Android plugin sets its flag the same way.
        lock.lock()
        pendingResult = nil
        isAwaiting = true
        lock.unlock()
        DispatchQueue.main.async { [weak self] in
            self?.startAppleAuthOnMainThread(request)
        }
        return nil
    }

    /// Starts Google sign-in in the system's authentication browser.
    ///
    /// Google refuses OAuth inside an embedded WKWebView, which is what the
    /// app's own UI is, so this runs Google's authorization-code flow with
    /// PKCE in an `ASWebAuthenticationSession` instead: the browser Safari
    /// shares cookies with, outside the app's WebView. The client is the
    /// app's **iOS** OAuth client, whose redirect is its reversed client id
    /// (`com.googleusercontent.apps.<id>:/oauth2redirect`), and which has no
    /// secret: the PKCE verifier stands in for one when the code is
    /// exchanged, here, for the ID token the pending result then holds.
    ///
    /// `requestJson` is `{"client_id": "...", "nonce": "..."}`; the nonce is
    /// optional and, when given, Google signs it into the ID token's `nonce`
    /// claim as it is, unhashed.
    @objc
    public func startGoogleAuthFromRust(_ requestJson: String) -> String? {
        guard let data = requestJson.data(using: .utf8),
              let request = try? JSONDecoder().decode(GoogleAuthRequest.self, from: data),
              let flow = GoogleAuthFlow(clientId: request.client_id, nonce: request.nonce) else {
            setPendingResult(nil)
            return nil
        }

        // Awaiting from this call on, as for Apple.
        lock.lock()
        pendingResult = nil
        isAwaiting = true
        lock.unlock()
        DispatchQueue.main.async { [weak self] in
            self?.startGoogleAuthOnMainThread(flow)
        }
        return nil
    }

    @objc
    public func getPendingResult() -> String? {
        lock.lock()
        defer { lock.unlock() }
        let result = pendingResult
        pendingResult = nil
        return result
    }

    @objc
    public func getAuthState() -> String? {
        lock.lock()
        defer { lock.unlock() }
        return isAwaiting ? "awaiting" : "idle"
    }

    func setPendingResult(_ result: String?) {
        lock.lock()
        pendingResult = result
        isAwaiting = false
        lock.unlock()
        DispatchQueue.main.async {
            self.controller = nil
            self.coordinator = nil
            self.webSession = nil
            self.webAnchor = nil
        }
    }

    private func startGoogleAuthOnMainThread(_ flow: GoogleAuthFlow) {
        let session = ASWebAuthenticationSession(
            url: flow.authorizationUrl,
            callbackURLScheme: flow.callbackScheme
        ) { [weak self] callbackUrl, _ in
            guard let self else { return }
            // Cancelled, or the browser failed: no token, as for Apple.
            guard let callbackUrl, let code = flow.code(from: callbackUrl) else {
                self.setPendingResult(nil)
                return
            }
            flow.exchange(code: code) { idToken in
                self.setPendingResult(idToken)
            }
        }
        let anchor = WebAuthenticationAnchor()
        session.presentationContextProvider = anchor
        // Share Safari's cookies, so an account already signed in to Google
        // there is offered without typing a password again.
        session.prefersEphemeralWebBrowserSession = false
        webSession = session
        webAnchor = anchor
        if !session.start() {
            setPendingResult(nil)
        }
    }

    private func startAppleAuthOnMainThread(_ authRequest: AppleAuthRequest) {
        let provider = ASAuthorizationAppleIDProvider()
        let request = provider.createRequest()
        request.requestedScopes = [.fullName, .email]
        request.state = authRequest.state
        request.nonce = Self.sha256(authRequest.nonce)

        let controller = ASAuthorizationController(authorizationRequests: [request])
        let coordinator = AppleSignInCoordinator(plugin: self)
        self.controller = controller
        self.coordinator = coordinator
        controller.delegate = coordinator
        controller.presentationContextProvider = coordinator
        controller.performRequests()
    }

    private static func sha256(_ value: String) -> String {
        SHA256.hash(data: Data(value.utf8)).map { String(format: "%02x", $0) }.joined()
    }
}

private struct GoogleAuthRequest: Decodable {
    let client_id: String
    let nonce: String?
}

/// One Google authorization-code + PKCE attempt: the URL to open, and what is
/// needed to check the redirect and exchange its code.
private struct GoogleAuthFlow {
    static let authorizationEndpoint = "https://accounts.google.com/o/oauth2/v2/auth"
    static let tokenEndpoint = URL(string: "https://oauth2.googleapis.com/token")!
    static let clientIdSuffix = ".apps.googleusercontent.com"

    let clientId: String
    let callbackScheme: String
    let redirectUri: String
    let state: String
    let verifier: String
    let authorizationUrl: URL

    /// Nil for a client id that is not an OAuth client's
    /// (`<id>.apps.googleusercontent.com`): its reversed form is the only
    /// redirect Google allows an iOS client.
    init?(clientId: String, nonce: String?) {
        let clientId = clientId.trimmingCharacters(in: .whitespacesAndNewlines)
        guard clientId.hasSuffix(Self.clientIdSuffix) else { return nil }
        let prefix = String(clientId.dropLast(Self.clientIdSuffix.count))
        guard !prefix.isEmpty,
              prefix.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-") }) else {
            return nil
        }
        self.clientId = clientId
        callbackScheme = "com.googleusercontent.apps.\(prefix)"
        redirectUri = "\(callbackScheme):/oauth2redirect"
        state = Self.randomUrlSafe(byteCount: 32)
        verifier = Self.randomUrlSafe(byteCount: 48)

        var components = URLComponents(string: Self.authorizationEndpoint)!
        var query = [
            URLQueryItem(name: "client_id", value: clientId),
            URLQueryItem(name: "redirect_uri", value: redirectUri),
            URLQueryItem(name: "response_type", value: "code"),
            URLQueryItem(name: "scope", value: "openid email profile"),
            URLQueryItem(name: "code_challenge", value: Self.challenge(for: verifier)),
            URLQueryItem(name: "code_challenge_method", value: "S256"),
            URLQueryItem(name: "state", value: state),
            URLQueryItem(name: "prompt", value: "select_account"),
        ]
        if let nonce, !nonce.isEmpty {
            query.append(URLQueryItem(name: "nonce", value: nonce))
        }
        components.queryItems = query
        guard let url = components.url else { return nil }
        authorizationUrl = url
    }

    /// The code in Google's redirect, if it is this attempt's (its `state`
    /// matches) and carries no error.
    func code(from callbackUrl: URL) -> String? {
        guard let items = URLComponents(url: callbackUrl, resolvingAgainstBaseURL: false)?.queryItems,
              items.first(where: { $0.name == "state" })?.value == state,
              items.first(where: { $0.name == "error" }) == nil,
              let code = items.first(where: { $0.name == "code" })?.value,
              !code.isEmpty else {
            return nil
        }
        return code
    }

    /// Exchanges `code` for the ID token, with the PKCE verifier in place of a
    /// client secret. Calls back with nil on any failure.
    func exchange(code: String, completion: @escaping (String?) -> Void) {
        var request = URLRequest(url: Self.tokenEndpoint)
        request.httpMethod = "POST"
        request.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
        let fields = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", clientId),
            ("redirect_uri", redirectUri),
            ("code_verifier", verifier),
        ]
        request.httpBody = Self.formBody(fields).data(using: .utf8)
        URLSession.shared.dataTask(with: request) { data, response, _ in
            guard let data,
                  (response as? HTTPURLResponse)?.statusCode == 200,
                  let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let idToken = object["id_token"] as? String,
                  !idToken.isEmpty else {
                completion(nil)
                return
            }
            completion(idToken)
        }.resume()
    }

    /// `application/x-www-form-urlencoded`, escaping everything but RFC 3986's
    /// unreserved characters (Google's codes hold `/`, and `URLComponents`
    /// leaves `+`, which a form reads as a space, alone).
    static func formBody(_ fields: [(String, String)]) -> String {
        let unreserved = CharacterSet(
            charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~"
        )
        func escape(_ value: String) -> String {
            value.addingPercentEncoding(withAllowedCharacters: unreserved) ?? ""
        }
        return fields.map { "\(escape($0.0))=\(escape($0.1))" }.joined(separator: "&")
    }

    static func challenge(for verifier: String) -> String {
        base64Url(Data(SHA256.hash(data: Data(verifier.utf8))))
    }

    /// `SystemRandomNumberGenerator` is the system's cryptographic source on
    /// Apple platforms.
    static func randomUrlSafe(byteCount: Int) -> String {
        var generator = SystemRandomNumberGenerator()
        return base64Url(Data((0..<byteCount).map { _ in UInt8.random(in: .min ... .max, using: &generator) }))
    }

    static func base64Url(_ data: Data) -> String {
        data.base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }
}

/// The window an authentication UI is presented over: the foreground scene's
/// key window.
private func currentPresentationAnchor() -> ASPresentationAnchor {
    for scene in UIApplication.shared.connectedScenes {
        guard let windowScene = scene as? UIWindowScene,
              windowScene.activationState == .foregroundActive else {
            continue
        }
        if let window = windowScene.windows.first(where: \.isKeyWindow) {
            return window
        }
        if let window = windowScene.windows.first {
            return window
        }
    }

    for scene in UIApplication.shared.connectedScenes {
        if let window = (scene as? UIWindowScene)?.windows.first {
            return window
        }
    }

    return ASPresentationAnchor()
}

private final class WebAuthenticationAnchor: NSObject, ASWebAuthenticationPresentationContextProviding {
    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        currentPresentationAnchor()
    }
}

private struct AppleAuthRequest: Decodable {
    let state: String
    let nonce: String
}

private final class AppleSignInCoordinator: NSObject, ASAuthorizationControllerDelegate,
    ASAuthorizationControllerPresentationContextProviding
{
    private let plugin: AuthPlugin

    init(plugin: AuthPlugin) {
        self.plugin = plugin
    }

    func presentationAnchor(for controller: ASAuthorizationController) -> ASPresentationAnchor {
        currentPresentationAnchor()
    }

    func authorizationController(
        controller: ASAuthorizationController,
        didCompleteWithAuthorization authorization: ASAuthorization
    ) {
        guard let credential = authorization.credential as? ASAuthorizationAppleIDCredential,
              let tokenData = credential.identityToken,
              let identityToken = String(data: tokenData, encoding: .utf8),
              let codeData = credential.authorizationCode,
              let authorizationCode = String(data: codeData, encoding: .utf8),
              let state = credential.state,
              !state.isEmpty else {
            plugin.setPendingResult(nil)
            return
        }

        var payload: [String: String] = [
            "identity_token": identityToken,
            "authorization_code": authorizationCode,
            "state": state,
        ]

        if let email = credential.email, !email.isEmpty {
            payload["email"] = email
        }

        let name = [credential.fullName?.givenName, credential.fullName?.familyName]
            .compactMap { $0 }
            .joined(separator: " ")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        if !name.isEmpty {
            payload["display_name"] = name
        }

        guard let data = try? JSONSerialization.data(withJSONObject: payload),
              let json = String(data: data, encoding: .utf8) else {
            plugin.setPendingResult(nil)
            return
        }
        plugin.setPendingResult(json)
    }

    func authorizationController(
        controller: ASAuthorizationController,
        didCompleteWithError error: Error
    ) {
        plugin.setPendingResult(nil)
    }
}
