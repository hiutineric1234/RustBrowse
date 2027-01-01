package app.sable.companion;

import android.os.Bundle;
import android.webkit.WebView;

/** Compiled only into the disposable emulator APK. No HTTP request or account. */
public final class PopupProbe extends BrowserActivity {
  private static final String SITE = "https://sable.test/opener";
  private static final String PAGE =
      "<!doctype html><meta name=viewport content='width=device-width'>"
      + "<title>Opening page</title><button style='width:100%;height:140px'>Open child</button>"
      + "<script>let child;const button=document.querySelector('button');"
      + "button.onclick=()=>{child=open('about:blank');"
      + "if(!child){button.textContent='No popup';return;}"
      + "child.document.write(`<!doctype html><meta name=viewport content='width=device-width'>"
      + "<title>Child window</title><button style='width:100%;height:140px' "
      + "onclick=\"opener.postMessage('received','https://sable.test')\">Return message</button>`);"
      + "child.document.close()};"
      + "onmessage=e=>{if(e.source===child&&e.data==='received'){"
      + "button.textContent=document.title='Parent confirmed';child.close()}}</script>";

  @Override
  protected void onCreate(Bundle state) {
    getIntent().putExtra("open", SITE);
    super.onCreate(state);
  }

  @Override
  WebView newWebView() {
    return new WebView(this) {
      private String observed;
      private final Runnable observeTitle = new Runnable() {
        @Override
        public void run() {
          if (!isAttachedToWindow() || isFinishing())
            return;
          String title = getTitle();
          if (title != null && !title.equals(observed)) {
            observed = title;
            if (title.equals("Opening page") || title.equals("Child window")
                || title.equals("Parent confirmed"))
              android.util.Log.i("SablePopupQA", title);
          }
          postDelayed(this, 150);
        }
      };
      @Override
      protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        post(observeTitle);
      }
      @Override
      protected void onDetachedFromWindow() {
        removeCallbacks(observeTitle);
        super.onDetachedFromWindow();
      }
      @Override
      public void loadUrl(String url) {
        if (SITE.equals(url))
          loadDataWithBaseURL(SITE, PAGE, "text/html", "utf-8", SITE);
      }
    };
  }
}
