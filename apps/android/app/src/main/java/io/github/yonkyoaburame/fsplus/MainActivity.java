package io.github.yonkyoaburame.fsplus;

import android.Manifest;
import android.app.Activity;
import android.app.DownloadManager;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.webkit.CookieManager;
import android.webkit.PermissionRequest;
import android.webkit.URLUtil;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Toast;
import androidx.webkit.WebViewCompat;
import androidx.webkit.WebViewFeature;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Collections;

/** Le site officiel FranceStudent IA, avec le script de FS Plus. */
public class MainActivity extends Activity {
    private static final String SITE = "https://ia.francestudent.org";
    private static final int FILES = 1;
    private static final int MICROPHONE = 2;

    private WebView web;
    private ValueCallback<Uri[]> files;
    private PermissionRequest microphone;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        web = new WebView(this);
        setContentView(web);
        WebSettings settings = web.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
 settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);

        // Le script n'est posé que sur le site officiel, avant ses propres scripts.
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
     WebViewCompat.addDocumentStartJavaScript(web, script(), Collections.singleton(SITE));
        } else {
     Toast.makeText(this, "Mets à jour Android System WebView pour avoir FS Plus.", Toast.LENGTH_LONG).show();
        }
 web.setWebViewClient(new WebViewClient() {
     @Override
     public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
         return outside(request.getUrl());
     }
 });
        web.setWebChromeClient(new WebChromeClient() {
     @Override
     public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback, FileChooserParams params) {
  if (files != null) files.onReceiveValue(null);
         files = callback;
         Intent pick = new Intent(Intent.ACTION_GET_CONTENT)
      .addCategory(Intent.CATEGORY_OPENABLE)
      .setType("*/*")
      .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, params.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE);
         try {
      startActivityForResult(pick, FILES);
      return true;
         } catch (ActivityNotFoundException e) {
      files = null;
      return false;
  }
     }

     @Override
            public void onPermissionRequest(PermissionRequest request) {
  boolean audio = Arrays.asList(request.getResources()).contains(PermissionRequest.RESOURCE_AUDIO_CAPTURE);
         if (!audio || !SITE.equals(origin(request.getOrigin()))) {
      request.deny();
         } else if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
      request.grant(new String[] {PermissionRequest.RESOURCE_AUDIO_CAPTURE});
         } else {
      microphone = request;
      requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, MICROPHONE);
         }
     }
        });
        web.setDownloadListener((url, agent, disposition, type, length) -> download(url, agent, disposition, type));
        if (state == null || web.restoreState(state) == null) web.loadUrl(SITE);
    }

    private static String origin(Uri url) {
        return url.getScheme() + "://" + url.getHost();
    }

    /** Un lien vers un autre site s'ouvre dans le navigateur, sauf pendant la connexion. */
    private boolean outside(Uri url) {
        String host = url.getHost() == null ? "" : url.getHost();
        boolean https = "https".equals(url.getScheme());
 boolean ours = host.equals("francestudent.org") || host.endsWith(".francestudent.org");
        String page = web.getUrl();
        if (https && (ours || page == null || !page.startsWith(SITE + "/"))) return false;
 if (https || "http".equals(url.getScheme()) || "mailto".equals(url.getScheme())) {
     try {
         startActivity(new Intent(Intent.ACTION_VIEW, url));
     } catch (ActivityNotFoundException e) {
  Toast.makeText(this, "Aucune application pour ouvrir ce lien.", Toast.LENGTH_SHORT).show();
     }
 }
        return true;
    }

    private void download(String url, String agent, String disposition, String type) {
        if (!url.startsWith("https://")) {
     Toast.makeText(this, "Ce téléchargement n'est pas encore pris en charge.", Toast.LENGTH_LONG).show();
     return;
        }
        String name = URLUtil.guessFileName(url, disposition, type);
        DownloadManager.Request request = new DownloadManager.Request(Uri.parse(url))
     .addRequestHeader("User-Agent", agent)
     .setMimeType(type)
     .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
        String cookies = CookieManager.getInstance().getCookie(url);
        if (cookies != null) request.addRequestHeader("Cookie", cookies);
        request.setDestinationInExternalFilesDir(this, Environment.DIRECTORY_DOWNLOADS, name);
        getSystemService(DownloadManager.class).enqueue(request);
 Toast.makeText(this, "Téléchargement de " + name, Toast.LENGTH_SHORT).show();
    }

    private static byte[] read(InputStream file) throws IOException {
 java.io.ByteArrayOutputStream all = new java.io.ByteArrayOutputStream();
        byte[] part = new byte[8192];
        for (int size; (size = file.read(part)) > 0; ) all.write(part, 0, size);
 return all.toByteArray();
    }

    private String script() {
        try (InputStream file = getAssets().open("fsplus.js")) {
     return new String(read(file), StandardCharsets.UTF_8);
 } catch (IOException e) {
     throw new IllegalStateException(e);
 }
    }

    @Override
    protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        if (code != FILES || files == null) return;
        Uri[] chosen = null;
 if (result == RESULT_OK && data != null) {
     if (data.getClipData() != null) {
         chosen = new Uri[data.getClipData().getItemCount()];
         for (int i = 0; i < chosen.length; i++) chosen[i] = data.getClipData().getItemAt(i).getUri();
     } else if (data.getData() != null) {
         chosen = new Uri[] {data.getData()};
     }
 }
        files.onReceiveValue(chosen);
        files = null;
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] names, int[] results) {
        super.onRequestPermissionsResult(code, names, results);
        if (code != MICROPHONE || microphone == null) return;
        if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
     microphone.grant(new String[] {PermissionRequest.RESOURCE_AUDIO_CAPTURE});
        } else {
     microphone.deny();
        }
        microphone = null;
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        web.saveState(state);
    }

    @Override
    protected void onPause() {
        CookieManager.getInstance().flush();
        super.onPause();
    }

    @Override
    public void onBackPressed() {
 if (web.canGoBack()) web.goBack();
        else super.onBackPressed();
    }
}
