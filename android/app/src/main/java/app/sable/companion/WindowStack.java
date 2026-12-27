package app.sable.companion;

import android.view.View;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.util.ArrayDeque;

/** Only retain live parents while the user is following a site-opened window.
 * Returning to an opener preserves its document and postMessage receiver. */
final class WindowStack {
  private static final class Parent {
    final Tabs.Page page;
    final WebView view;
    Parent(Tabs.Page page, WebView view) {
      this.page = page;
      this.view = view;
    }
  }
  private final ArrayDeque<Parent> parents = new ArrayDeque<>();

  void push(Tabs.Page page, WebView view) {
    view.setVisibility(View.GONE);
    parents.push(new Parent(page, view));
  }

  boolean contains(Tabs.Page page, WebView view) {
    for (Parent p : parents)
      if (p.page == page && p.view == view)
        return true;
    return false;
  }

  WebView take(Tabs.Page page) {
    while (!parents.isEmpty()) {
      Parent p = parents.pop();
      if (p.page == page) {
        p.view.setVisibility(View.VISIBLE);
        return p.view;
      }
      p.page.opener = null;
      release(p.view);
    }
    return null;
  }

  void clear() {
    take(null);
  }

  void processGone(WebView view) {
    if (parents.removeIf(p -> p.view == view))
      view.destroy();
  }

  void pause() {
    for (Parent p : parents) p.view.onPause();
  }
  void resume() {
    for (Parent p : parents) p.view.onResume();
  }

  static void release(WebView view) {
    view.stopLoading();
    view.setWebChromeClient(null);
    view.setWebViewClient(new WebViewClient());
    view.destroy();
  }
}
