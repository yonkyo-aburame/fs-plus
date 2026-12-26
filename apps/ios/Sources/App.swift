import UIKit
import WebKit

/// Le site officiel FranceStudent IA, avec le script de FS Plus.
@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(
 _ application: UIApplication,
        didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?
    ) -> Bool {
        let window = UIWindow(frame: UIScreen.main.bounds)
 window.rootViewController = SiteController()
        window.makeKeyAndVisible()
 self.window = window
        return true
    }
}

final class SiteController: UIViewController, WKNavigationDelegate, WKUIDelegate {
    private let host = "ia.francestudent.org"
    private var web: WKWebView!

    override func viewDidLoad() {
 super.viewDidLoad()
 view.backgroundColor = .systemBackground
        let settings = WKWebViewConfiguration()
        settings.allowsInlineMediaPlayback = true
        // Le script vérifie lui-même qu'il est sur le site officiel.
        if let file = Bundle.main.url(forResource: "fsplus", withExtension: "js"),
           let source = try? String(contentsOf: file, encoding: .utf8) {
     settings.userContentController.addUserScript(
         WKUserScript(source: source, injectionTime: .atDocumentStart, forMainFrameOnly: true))
 }
        web = WKWebView(frame: .zero, configuration: settings)
        web.navigationDelegate = self
        web.uiDelegate = self
        web.allowsBackForwardNavigationGestures = true
        web.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(web)
 let safe = view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
     web.topAnchor.constraint(equalTo: safe.topAnchor),
            web.leadingAnchor.constraint(equalTo: safe.leadingAnchor),
     web.trailingAnchor.constraint(equalTo: safe.trailingAnchor),
     web.bottomAnchor.constraint(equalTo: view.bottomAnchor),
 ])
        web.load(URLRequest(url: URL(string: "https://\(host)/")!))
    }

    /// Un lien vers un autre site s'ouvre dans Safari, sauf pendant la connexion.
    func webView(
        _ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
        guard let url = action.request.url else { return decisionHandler(.cancel) }
        let target = url.host ?? ""
        let ours = target == "francestudent.org" || target.hasSuffix(".francestudent.org")
 if action.navigationType == .linkActivated, !ours, webView.url?.host == host,
           ["https", "http", "mailto"].contains(url.scheme ?? "") {
     UIApplication.shared.open(url)
     return decisionHandler(.cancel)
 }
        decisionHandler(["https", "about", "blob"].contains(url.scheme ?? "") ? .allow : .cancel)
    }

    /// Un lien prévu pour une nouvelle fenêtre s'ouvre dans la même page.
    func webView(
        _ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
        for action: WKNavigationAction, windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
        webView.load(action.request)
        return nil
    }

    func webView(
        _ webView: WKWebView, requestMediaCapturePermissionFor origin: WKSecurityOrigin,
        initiatedByFrame frame: WKFrameInfo, type: WKMediaCaptureType,
        decisionHandler: @escaping (WKPermissionDecision) -> Void
    ) {
        decisionHandler(origin.host == host ? .prompt : .deny)
    }

    func webView(
        _ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String,
        initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping () -> Void
    ) {
 let alert = UIAlertController(title: nil, message: message, preferredStyle: .alert)
        alert.addAction(UIAlertAction(title: "OK", style: .default) { _ in completionHandler() })
        present(alert, animated: true)
    }

    func webView(
        _ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String,
        initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping (Bool) -> Void
    ) {
        let alert = UIAlertController(title: nil, message: message, preferredStyle: .alert)
 alert.addAction(UIAlertAction(title: "Annuler", style: .cancel) { _ in completionHandler(false) })
        alert.addAction(UIAlertAction(title: "OK", style: .default) { _ in completionHandler(true) })
        present(alert, animated: true)
    }
}
