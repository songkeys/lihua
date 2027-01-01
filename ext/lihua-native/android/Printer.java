package io.github.songkeys.lihua;

import android.app.Activity;
import android.print.PrintAttributes;
import android.print.PrintManager;
import android.webkit.WebView;
import android.webkit.WebViewClient;

/** Has Android ask how a page is to be printed, which is also where it makes a PDF. */
final class Printer {
    /** What holds the page. Android asks it for its sheets later on, when nobody else knows of it any more. */
    private static WebView view;

    static void print(Activity over, String page, String title) {
        view = new WebView(over);
        view.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                PrintAttributes any = new PrintAttributes.Builder().build();
                over.getSystemService(PrintManager.class).print(title, view.createPrintDocumentAdapter(title), any);
            }
        });
        view.loadDataWithBaseURL(null, page, "text/html", "utf-8", null);
    }
}
