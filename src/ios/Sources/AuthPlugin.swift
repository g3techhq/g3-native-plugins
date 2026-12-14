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
    /// Why the last sign-in failed, apart from the user backing out. A missing
    /// result alone reads as a cancel, so without this a missing entitlement
    /// or a refused token exchange would look like the user changing their
    /// mind.
    private var pendingError: String?

    @objc
    public func startAppleAuthFromRust(_ requestJson: String) -> String? {
        guard let data = requestJson.data(using: .utf8),
              let request = try? JSONDecoder().decode(AppleAuthRequest.self, from: data),
              !request.state.isEmpty,
              !request.nonce.isEmpty else {
            setPendingResult(nil, error: "The Apple sign-in request could not be decoded.")
            return nil
        }

        // Awaiting from this call on, not from when the main queue gets to
        // it: Rust reads the state right after this returns, and an "idle"
        // answer then reads as a cancelled sign-in while the sheet is still
        // opening. The Android plugin sets its flag the same way.
        lock.lock()
        pendingResult = nil
        pendingError = nil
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
            setPendingResult(nil, error: "The Google sign-in request or its client id is not valid.")
            return nil
        }

        // Awaiting from this call on, as for Apple.
        lock.lock()
        pendingResult = nil
        pendingError = nil
        isAwaiting = true
        lock.unlock()
        DispatchQueue.main.async { [weak self] in
            self?.startGoogleAuthOnMainThread(flow)
        }
        return nil
    }

    /// Rust hands over the function `RustNotify` calls when an attempt settles.
    @objc
    public func setNotifyFromRust(_ address: UInt64) {
        RustNotify.set(address)
    }

    @objc
    public func getPendingResult() -> String? {
        lock.lock()
        defer { lock.unlock() }
        let result = pendingResult
        pendingResult = nil
        return result
    }

    /// Why the last sign-in failed, or nil when it succeeded, was cancelled,
    /// or has already been reported. Rust reads this before the result.
    @objc
    public func getPendingError() -> String? {
        lock.lock()
        defer { lock.unlock() }
        let error = pendingError
        pendingError = nil
        return error
    }

    @objc
    public func getAuthState() -> String? {
        lock.lock()
        defer { lock.unlock() }
        return isAwaiting ? "awaiting" : "idle"
    }

    /// Settles the attempt, whichever way it went (a nil result and error is
    /// a cancel), and tells Rust once the outcome is stored.
    func setPendingResult(_ result: String?, error: String? = nil) {
        lock.lock()
        pendingResult = result
        pendingError = error
        isAwaiting = false
        lock.unlock()
        RustNotify.send("auth", "result")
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
        ) { [weak self] callbackUrl, error in
            guard let self else { return }
            if let error {
                // Closing the sheet is the user's answer, not a failure.
                let cancelled = (error as? ASWebAuthenticationSessionError)?.code == .canceledLogin
                self.setPendingResult(nil, error: cancelled ? nil : AuthPlugin.describe(error, "Google sign-in failed"))
                return
            }
            guard let callbackUrl else {
                self.setPendingResult(nil, error: "Google sign-in returned no redirect.")
                return
            }
            guard let code = flow.code(from: callbackUrl) else {
                self.setPendingResult(nil, error: flow.redirectError(callbackUrl))
                return
            }
            flow.exchange(code: code) { idToken, failure in
                self.setPendingResult(idToken, error: failure)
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
            setPendingResult(nil, error: "The Google sign-in browser could not be opened.")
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

    /// A short message for a failure, with the error's domain and code: the
    /// part that says which failure it was when the description is generic.
    static func describe(_ error: Error, _ what: String) -> String {
        let nsError = error as NSError
        return "\(what): \(nsError.localizedDescription) (\(nsError.domain) \(nsError.code))"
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

    /// Why a redirect carried no usable code: Google's own `error` when it
    /// sent one, otherwise a `state` that is not this attempt's.
    func redirectError(_ callbackUrl: URL) -> String {
        let items = URLComponents(url: callbackUrl, resolvingAgainstBaseURL: false)?.queryItems ?? []
        if let error = items.first(where: { $0.name == "error" })?.value {
            return "Google sign-in was refused: \(error)."
        }
        return "Google sign-in returned a redirect for another attempt, or no code."
    }

    /// Exchanges `code` for the ID token, with the PKCE verifier in place of a
    /// client secret. Calls back with the token, or with nil and why.
    func exchange(code: String, completion: @escaping (String?, String?) -> Void) {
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
        URLSession.shared.dataTask(with: request) { data, response, error in
            if let error {
                completion(nil, AuthPlugin.describe(error, "Google token exchange failed"))
                return
            }
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            let object = data.flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] }
            guard status == 200 else {
                // Google names the problem (`invalid_grant`, `invalid_client`)
                // in the body's `error`.
                let reason = (object?["error"] as? String).map { ", \($0)" } ?? ""
                completion(nil, "Google token exchange failed: HTTP \(status)\(reason).")
                return
            }
            guard let idToken = object?["id_token"] as? String, !idToken.isEmpty else {
                completion(nil, "Google token exchange returned no ID token.")
                return
            }
            completion(idToken, nil)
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
            plugin.setPendingResult(nil, error: "Sign in with Apple returned an incomplete credential.")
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
            plugin.setPendingResult(nil, error: "Sign in with Apple's result could not be encoded.")
            return
        }
        plugin.setPendingResult(json)
    }

    func authorizationController(
        controller: ASAuthorizationController,
        didCompleteWithError error: Error
    ) {
        // Backing out is the user's answer, not a failure. Anything else is,
        // most often a missing `com.apple.developer.applesignin` entitlement,
        // which iOS reports as an unknown error (code 1000) the moment the
        // request is made.
        if (error as? ASAuthorizationError)?.code == .canceled {
            plugin.setPendingResult(nil)
        } else {
            plugin.setPendingResult(nil, error: AuthPlugin.describe(error, "Sign in with Apple failed"))
        }
    }
}
