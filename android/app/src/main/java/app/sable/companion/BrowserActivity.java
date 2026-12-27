package app.sable.companion;

import android.annotation.SuppressLint;
import android.app.*;
import android.content.*;
import android.graphics.*;
import android.graphics.drawable.*;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.text.*;
import android.view.*;
import android.view.inputmethod.*;
import android.webkit.*;
import android.widget.*;
import java.util.*;
import org.json.JSONObject;

/**
 * Native controls above the Android system WebView. Background pages keep URLs
 * and scroll positions, so a large restored session creates just one WebView.
 */
public class BrowserActivity extends Activity {
  static final int BACK = 0xff111819, SURFACE = 0xff202a2a, FG = 0xffecf1ef, MINT = 0xff9fe6c7,
                   DIM = 0xffacb8b5;
  private boolean zh, restoreScroll, secret;
  private HomeOptions home;
  private AudioTools audio;
  private Tabs tabs;
  private Library library;
  private LinearLayout root, toolbar, nav;
  private FrameLayout content;
  private ProgressBar progress;
  private EditText address;
  private TextView switcher;
  private WebView browser;
  private final WindowStack parents = new WindowStack();
  private boolean fullPage;
  private View movie;
  private WebChromeClient.CustomViewCallback movieExit;
  private String tr(String e, String c) {
    return zh ? c : e;
  }
  private int dp(float x) {
    return Math.round(x * getResources().getDisplayMetrics().density);
  }
  private LinearLayout row(boolean vertical) {
    LinearLayout r = new LinearLayout(this);
    r.setOrientation(vertical ? LinearLayout.VERTICAL : LinearLayout.HORIZONTAL);
    r.setGravity(Gravity.CENTER_VERTICAL);
    return r;
  }
  private LinearLayout.LayoutParams flex(int height) {
    return new LinearLayout.LayoutParams(0, height, 1);
  }
  private TextView label(String s, int pt, int color, boolean bold) {
    TextView l = new TextView(this);
    l.setText(s);
    l.setTextSize(pt);
    l.setTextColor(color);
    l.setTypeface(Typeface.create(bold ? "sans-serif-medium" : "sans-serif", 0));
    l.setIncludeFontPadding(false);
    l.setGravity(Gravity.CENTER);
    l.setSingleLine(true);
    l.setEllipsize(TextUtils.TruncateAt.END);
    return l;
  }
  private GradientDrawable shape(int fill) {
    return Glass.surface(this, fill, 15);
  }
  private TextView button(String text, String desc, int pt, int fill, View.OnClickListener fn) {
    TextView b = label(text, pt, fill == MINT ? BACK : FG, true);
    b.setContentDescription(desc);
    b.setBackground(new RippleDrawable(
        android.content.res.ColorStateList.valueOf(0x486eaa94), shape(fill), shape(-1)));
    b.setOnClickListener(fn);
    b.setFocusable(true);
    return b;
  }
  private void space(LinearLayout box, int h) {
    box.addView(new Space(this), 1, dp(h));
  }
  private void gap(LinearLayout box, int w) {
    box.addView(new Space(this), dp(w), 1);
  }
  private void notice(String s) {
    Toast.makeText(this, s, Toast.LENGTH_SHORT).show();
  }
  @Override
  protected void onCreate(Bundle state) {
    secret = this instanceof IncognitoActivity;
    super.onCreate(secret ? null : state);
    zh = Locale.getDefault().getLanguage().equals("zh");
    if (secret && !((IncognitoActivity) this).ready()) {
      notice(tr("A separate private session is unavailable.", "無法開啟獨立無痕視窗。"));
      finish();
      return;
    }
    if (!secret)
      library = new Library(this);
    home = new HomeOptions(this, zh, secret, () -> {
      if (tabs != null && tabs.active().url.isEmpty())
        display();
    });
    audio = new AudioTools(this, zh);
    try {
      tabs = secret ? new Tabs() : new Tabs(this);
    } catch (Exception e) {
      new AlertDialog.Builder(this)
          .setMessage(
              tr("Can't read this session. Your data was kept.", "無法讀取分頁。原有資料已保留。"))
          .setPositiveButton(android.R.string.ok, (d, i) -> finish())
          .setCancelable(false)
          .show();
      return;
    }
    root = row(true);
    if (secret) {
      root.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
      if (Build.VERSION.SDK_INT >= 29)
        root.setImportantForContentCapture(View.IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS);
    }
    root.setBackground(Glass.sky());
    root.setGravity(Gravity.TOP);
    root.setOnApplyWindowInsetsListener((v, i) -> {
      if (immersive() && Build.VERSION.SDK_INT >= 30) {
        Insets in = i.getInsets(WindowInsets.Type.displayCutout() | WindowInsets.Type.captionBar()
            | WindowInsets.Type.ime());
        v.setPadding(in.left, in.top, in.right, in.bottom);
      } else {
        v.setPadding(i.getSystemWindowInsetLeft(), i.getSystemWindowInsetTop(),
            i.getSystemWindowInsetRight(), i.getSystemWindowInsetBottom());
      }
      return i;
    });
    setContentView(root);
    root.requestApplyInsets();
    toolbar = row(false);
    toolbar.setPadding(dp(12), dp(8), dp(8), dp(6));
    address = new EditText(this);
    address.setSingleLine();
    address.setTextSize(16);
    address.setTextColor(FG);
    address.setHintTextColor(DIM);
    address.setHint(tr("Search or type a URL", "搜尋或輸入網址"));
    address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
    address.setBackground(shape(SURFACE));
    address.setPadding(dp(15), 0, dp(12), 0);
    address.setSelectAllOnFocus(true);
    address.setSaveEnabled(!secret);
    address.setImeOptions(EditorInfo.IME_ACTION_GO
        | (secret ? EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING : 0));
    address.setFilters(new InputFilter[] {new InputFilter.LengthFilter(4096)});
    address.setOnKeyListener((v, key, event) -> {
      if (key != KeyEvent.KEYCODE_ENTER && key != KeyEvent.KEYCODE_NUMPAD_ENTER)
        return false;
      if (event.getAction() == KeyEvent.ACTION_DOWN && event.getRepeatCount() == 0) {
        enter(address.getText().toString());
      }
      return true;
    });
    address.setOnEditorActionListener((v, key, event) -> {
      if ((event == null && key == EditorInfo.IME_ACTION_UNSPECIFIED)
          || key == EditorInfo.IME_ACTION_GO || key == EditorInfo.IME_ACTION_DONE
          || (event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER
              && event.getAction() == KeyEvent.ACTION_DOWN)) {
        enter(v.getText().toString());
        return true;
      }
      return false;
    });
    toolbar.addView(address, flex(dp(47)));
    gap(toolbar, 5);
    TextView go = button("↻", tr("Reload", "重新載入"), 23, 0, v -> {
      if (address.hasFocus())
        enter(address.getText().toString());
      else if (browser != null)
        browser.reload();
      else
        focus();
    });
    address.setOnFocusChangeListener((v, focused) -> {
      go.setText(focused ? "➜" : "↻");
      go.setTextColor(focused ? MINT : FG);
      go.setContentDescription(focused ? tr("Go", "前往") : tr("Reload", "重新載入"));
    });
    toolbar.addView(go, dp(44), dp(48));
    toolbar.addView(
        button("•••", tr("Page options", "網頁選項"), 16, 0, v -> more()), dp(45), dp(48));
    root.addView(toolbar, -1, -2);
    progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
    progress.setMax(100);
    progress.setVisibility(View.INVISIBLE);
    root.addView(progress, -1, dp(2));
    content = new FrameLayout(this);
    content.setFocusableInTouchMode(true);
    root.addView(content, new LinearLayout.LayoutParams(-1, 0, 1));
    nav = row(false);
    nav.setBackground(Glass.surface(this, 0xff15212c, 18));
    nav.setPadding(dp(8), dp(4), dp(8), dp(5));
    nav.addView(button("‹", tr("Back", "上一頁"), 34, 0, v -> back(false)), flex(dp(50)));
    nav.addView(button("›", tr("Forward", "下一頁"), 34, 0, v -> {
      if (browser != null && browser.canGoForward())
        browser.goForward();
    }), flex(dp(50)));
    nav.addView(button("＋", tr("New tab", "新分頁"), 24, 0, v -> add(null)), flex(dp(50)));
    switcher = button("", tr("Tabs and groups", "分頁及群組"), 16, SURFACE, v -> tabsDialog());
    nav.addView(switcher, flex(dp(46)));
    gap(nav, 4);
    nav.addView(secret
            ? button(tr("End", "結束"), tr("End Incognito", "結束無痕模式"), 14, 0, v -> finish())
            : button(tr("Library", "書籤"), tr("Library and sync", "書籤及同步"), 14, 0,
                v -> openLibrary()),
        new LinearLayout.LayoutParams(dp(76), dp(48)));
    LinearLayout.LayoutParams navSize = new LinearLayout.LayoutParams(-1, -2);
    navSize.setMargins(dp(8), dp(3), dp(8), dp(5));
    root.addView(nav, navSize);
    if (Build.VERSION.SDK_INT >= 33)
      getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
          android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, () -> back(true));
    String incoming = getIntent().getStringExtra("open");
    if (!secret && state == null && Library.valid(incoming))
      add(incoming);
    else
      display();
  }
  @Override
  protected void onNewIntent(Intent intent) {
    super.onNewIntent(intent);
    if (!secret && tabs != null && Library.valid(intent.getStringExtra("open")))
      add(intent.getStringExtra("open"));
  }
  private void openLibrary() {
    startActivity(new Intent(this, MainActivity.class));
  }
  private void focus() {
    address.requestFocus();
    address.selectAll();
    getSystemService(InputMethodManager.class)
        .showSoftInput(address, InputMethodManager.SHOW_IMPLICIT);
  }
  private void keyboardOff() {
    getSystemService(InputMethodManager.class).hideSoftInputFromWindow(address.getWindowToken(), 0);
    content.requestFocus();
  }
  private void enter(String text) {
    String s = text.trim();
    if (s.isEmpty())
      return;
    try {
      if (!s.contains("://") && (!s.contains(".") || s.contains(" "))
          && !s.startsWith("localhost:")) {
        if (s.matches("^[a-zA-Z][a-zA-Z0-9+.-]*:.*"))
          throw new Exception();
        s = home.search(s);
      }
      navigate(WebLinks.normalize(s, WebLinks.LIVE));
    } catch (Exception e) {
      notice(tr("Enter a web link or search.", "請輸入網址或搜尋。"));
    }
  }
  private void remember() {
    if (tabs == null)
      return;
    if (browser != null && !restoreScroll)
      tabs.active().scroll = browser.getScrollY();
    tabs.persist();
  }
  private void add(String url) {
    remember();
    tabs.add(tabs.active().group);
    if (url != null)
      tabs.active().url = url;
    display();
  }
  private void navigate(String url) {
    if (!WebLinks.navigable(url))
      return;
    keyboardOff();
    Tabs.Page page = tabs.active();
    parents.clear();
    page.opener = null;
    page.url = url;
    page.title = "";
    page.scroll = 0;
    restoreScroll = false;
    tabs.persist();
    address.setText(url);
    if (browser == null)
      display();
    else
      browser.loadUrl(url);
  }
  private void dispose() {
    if (audio != null)
      audio.resetPage();
    if (fullPage)
      setFullPage(false);
    if (movie != null)
      hideMovie();
    if (browser != null) {
      WebView old = browser;
      browser = null;
      content.removeView(old);
      WindowStack.release(old);
    }
  }
  private void showAddress(Tabs.Page page) {
    progress.setVisibility(View.INVISIBLE);
    keyboardOff();
    address.setText(page.url);
    address.setSelection(0);
    switcher.setText(String.valueOf(tabs.count(page.group)));
    switcher.setContentDescription(
        tr("Tabs and groups, ", "分頁及群組，") + page.group + ", " + tabs.open.size());
    tabs.persist();
  }
  private void display() {
    dispose();
    content.removeAllViews();
    Tabs.Page page = tabs.active();
    WebView previous = parents.take(page);
    if (previous == null) {
      for (Tabs.Page item : tabs.open) item.opener = null;
    } else if (WebLinks.navigable(previous.getUrl())) {
      page.url = previous.getUrl();
    }
    showAddress(page);
    restoreScroll = previous == null && page.scroll > 0;
    if (previous != null) {
      browser = previous;
      content.addView(previous, -1, -1);
    } else if (page.url.isEmpty() || page.url.equals("about:blank")) {
      page.url = "";
      address.setText("");
      startPage();
    } else {
      browser = createPage(page);
      content.addView(browser, -1, -1);
      browser.loadUrl(page.url);
    }
  }

  WebView newWebView() {
    return new WebView(this);
  }

  private boolean openChild(Tabs.Page page, WebView view, boolean gesture, android.os.Message result) {
    if (!gesture || view != browser || page != tabs.active() || isFinishing()
        || !(result.obj instanceof WebView.WebViewTransport))
      return false;
    Tabs.Page child = new Tabs.Page(page.group);
    child.url = "about:blank";
    child.opener = page;
    WebView next = createPage(child);
    remember();
    if (movie != null)
      hideMovie();
    if (fullPage)
      setFullPage(false);
    audio.resetPage();
    parents.push(page, view);
    content.removeView(view);
    tabs.open.add(child);
    tabs.index = tabs.open.size() - 1;
    browser = next;
    restoreScroll = false;
    showAddress(child);
    content.addView(next, -1, -1);
    // Let the runtime supply the target, opener and original request body.
    ((WebView.WebViewTransport) result.obj).setWebView(next);
    result.sendToTarget();
    return true;
  }

  private void closeChild(Tabs.Page child) {
    if (secret && tabs.open.size() == 1) {
      finish();
      return;
    }
    tabs.close(child);
    display();
  }

  @SuppressLint("SetJavaScriptEnabled")
  private WebView createPage(Tabs.Page page) {
    WebView w = newWebView();
    w.setBackgroundColor(BACK);
    WebSettings s = w.getSettings();
    if (secret) {
      w.setSaveEnabled(false);
      s.setCacheMode(WebSettings.LOAD_NO_CACHE);
      s.setSaveFormData(false);
    }
    s.setJavaScriptEnabled(true);
    s.setDomStorageEnabled(true);
    s.setAllowFileAccess(false);
    s.setAllowContentAccess(false);
    s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
    s.setSafeBrowsingEnabled(true);
    s.setBuiltInZoomControls(true);
    s.setDisplayZoomControls(false);
    s.setLoadWithOverviewMode(true);
    s.setUseWideViewPort(true);
    s.setSupportMultipleWindows(true);
    s.setJavaScriptCanOpenWindowsAutomatically(false);
    CookieManager.getInstance().setAcceptThirdPartyCookies(w, false);
    w.setWebViewClient(new WebViewClient() {
      private boolean allowed(String url) {
        return WebLinks.navigable(url) || ("about:blank".equals(url) && page.opener != null);
      }
      @Override
      public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
        return request.isForMainFrame() && !allowed(request.getUrl().toString());
      }
      @Override
      public void onPageStarted(WebView v, String url, Bitmap icon) {
        if (v != browser && !parents.contains(page, v))
          return;
        if (!allowed(url)) {
          v.stopLoading();
          return;
        }
        if (v != browser) {
          page.url = url;
          page.scroll = 0;
          tabs.persist();
          return;
        }
        audio.resetPage();
        checkOrigin(page.url, url);
        if (!url.equals(page.url)) {
          page.scroll = 0;
          restoreScroll = false;
          page.title = "";
        }
        page.url = url;
        if (!address.hasFocus())
          address.setText(url);
        tabs.persist();
      }
      @Override
      public void doUpdateVisitedHistory(WebView v, String url, boolean reload) {
        if (v == browser && allowed(url)) {
          checkOrigin(page.url, url);
          page.url = url;
          if (!address.hasFocus())
            address.setText(url);
          tabs.persist();
        }
      }
      @Override
      public void onPageFinished(WebView v, String url) {
        if (v != browser || !url.equals(page.url))
          return;
        if (!address.hasFocus()) {
          address.setText(page.url);
          address.setSelection(0);
        }
        if (restoreScroll)
          v.postDelayed(() -> {
            if (v == browser && restoreScroll) {
              v.scrollTo(0, page.scroll);
              restoreScroll = false;
            }
          }, 220);
      }
      @Override
      public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail info) {
        if (v == browser) {
          if (fullPage)
            setFullPage(false);
          hideMovie();
          audio.resetPage();
          content.removeView(v);
          browser = null;
          v.destroy();
          progress.setVisibility(View.INVISIBLE);
          content.addView(button(tr("Page stopped. Reload", "網頁停止，重新載入"), "Reload", 16,
                              SURFACE, b -> display()),
              -1, -1);
        } else {
          parents.processGone(v);
        }
        return true;
      }
    });
    w.setWebChromeClient(new WebChromeClient() {
      @Override
      public boolean onCreateWindow(WebView v, boolean dialog, boolean gesture, android.os.Message result) {
        return openChild(page, v, gesture, result);
      }
      @Override
      public void onCloseWindow(WebView v) {
        v.post(() -> {
          if (!isFinishing() && v == browser && page == tabs.active() && page.opener != null)
            closeChild(page);
        });
      }
      @Override
      public void onProgressChanged(WebView v, int n) {
        if (v == browser) {
          progress.setProgress(n);
          if (!immersive())
            progress.setVisibility(n < 100 ? View.VISIBLE : View.INVISIBLE);
        }
      }
      @Override
      public void onReceivedTitle(WebView v, String title) {
        if ((v == browser || parents.contains(page, v)) && title != null) {
          String titleText = Library.cleanTitle(title, 180);
          if (!page.title.equals(titleText)) {
            page.title = titleText;
            tabs.persist();
          }
        }
      }
      @Override
      public void onShowCustomView(View view, CustomViewCallback callback) {
        if (w != browser || movie != null) {
          callback.onCustomViewHidden();
          return;
        }
        movie = view;
        movieExit = callback;
        content.addView(view, new FrameLayout.LayoutParams(-1, -1, Gravity.CENTER));
        updateScreen();
      }
      @Override
      public void onHideCustomView() {
        if (w == browser)
          hideMovie();
      }
    });
    return w;
  }
  private void hideMovie() {
    if (movie == null)
      return;
    content.removeView(movie);
    movie = null;
    updateScreen();
    WebChromeClient.CustomViewCallback c = movieExit;
    movieExit = null;
    if (c != null)
      c.onCustomViewHidden();
  }
  private boolean immersive() {
    return movie != null || fullPage;
  }
  private void checkOrigin(String previous, String next) {
    if (!fullPage)
      return;
    Uri from = Uri.parse(previous), to = Uri.parse(next);
    if (!Objects.equals(from.getScheme(), to.getScheme())
        || !Objects.equals(from.getEncodedAuthority(), to.getEncodedAuthority()))
      setFullPage(false);
  }
  private void setFullPage(boolean on) {
    if (on && browser == null) {
      notice(tr("Open a page first.", "請先開啟網頁。"));
      return;
    }
    if (on)
      keyboardOff();
    fullPage = on;
    updateScreen();
    if (on) {
      browser.requestFocus();
      notice(tr("Press Back to exit full screen", "按返回鍵退出全螢幕"));
    }
  }
  @SuppressWarnings("deprecation")
  private void updateScreen() {
    boolean on = immersive();
    toolbar.setVisibility(on ? View.GONE : View.VISIBLE);
    nav.setVisibility(on ? View.GONE : View.VISIBLE);
    progress.setVisibility(on ? View.GONE : View.INVISIBLE);
    if (Build.VERSION.SDK_INT >= 30) {
      WindowInsetsController controls = getWindow().getInsetsController();
      if (controls != null) {
        int bars = WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars();
        if (on) {
          controls.setSystemBarsBehavior(
              WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
          controls.hide(bars);
        } else {
          controls.show(bars);
          controls.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_DEFAULT);
        }
      }
    } else {
      getWindow().getDecorView().setSystemUiVisibility(on ? View.SYSTEM_UI_FLAG_FULLSCREEN
                  | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                                                          : View.SYSTEM_UI_FLAG_VISIBLE);
    }
    root.requestApplyInsets();
  }
  @Override
  public void onWindowFocusChanged(boolean focused) {
    super.onWindowFocusChanged(focused);
    if (focused && immersive())
      updateScreen();
  }
  @Override
  public boolean onKeyDown(int keyCode, KeyEvent event) {
    if (immersive() && keyCode == KeyEvent.KEYCODE_ESCAPE) {
      if (event.getRepeatCount() == 0)
        back(false);
      return true;
    }
    return super.onKeyDown(keyCode, event);
  }
  private void startPage() {
    ScrollView sc = new ScrollView(this);
    sc.setFillViewport(true);
    LinearLayout main = row(true);
    main.setPadding(dp(20), dp(18), dp(20), dp(22));
    main.setGravity(Gravity.CENTER);
    main.addView(new MainActivity.Orbit(this), dp(160), dp(96));
    space(main, 12);
    main.addView(label(secret ? tr("Incognito", "無痕模式") : "Sable", 38, FG, true));
    space(main, 10);
    TextView group = label(tabs.active().group + "   ▾", 15, MINT, true);
    group.setOnClickListener(v -> tabsDialog());
    main.addView(group, -1, dp(43));
    space(main, 18);
    String engine = tr("Search with ", "搜尋器  ") + HomeOptions.ENGINES[home.engine] + "   ▾";
    main.addView(button(engine, tr("Search engine", "搜尋器"), 15, SURFACE,
        v -> home.chooseEngine()), -1, dp(49));
    space(main, 14);
    if (secret) {
      TextView caption = label(tr(
          "Closing this window discards its tabs and site data. Websites and your network may still see your activity.",
          "關閉視窗後會清除無痕分頁及網站資料。網站和網絡供應商仍可能知道你的瀏覽活動。"),
          15, DIM, false);
      caption.setSingleLine(false);
      caption.setLineSpacing(dp(3), 1);
      main.addView(caption, -1, -2);
      space(main, 20);
      String end = tr("End Incognito", "結束無痕模式");
      main.addView(button(end, end, 15, MINT, v -> finish()), -1, dp(52));
    } else {
      int count = home.sites.size();
      for (int i = 0; i <= count; i += 2) {
        LinearLayout strip = row(false);
        for (int j = i; j < i + 2 && j <= count; j++) {
          final int index = j;
          if (j < count) {
            String[] site = home.sites.get(j);
            TextView icon = button(site[0], site[0], 15, SURFACE, v -> navigate(site[1]));
            icon.setOnLongClickListener(v -> {
              home.actions(index);
              return true;
            });
            strip.addView(icon, flex(dp(52)));
          } else {
            String add = tr("Add site", "新增網站");
            strip.addView(button("＋  " + add, add, 15, SURFACE, v -> home.edit(-1, "")),
                flex(dp(52)));
          }
          if (j == i && j < count)
            gap(strip, 10);
        }
        main.addView(strip, -1, -2);
        space(main, 10);
      }
      if (count > 0)
        main.addView(label(tr("Hold a site to edit shortcuts", "長按網站可編輯捷徑"), 13, DIM, false));
      space(main, 13);
      String sync = tr("Bookmarks & sync", "書籤及同步");
      main.addView(button(sync, sync, 15, MINT, v -> openLibrary()), -1, dp(52));
    }
    sc.addView(main, -1, -2);
    content.addView(sc, -1, -1);
  }

  static AlertDialog showDialog(Activity context, AlertDialog.Builder builder) {
    AlertDialog dialog = builder.create();
    if (context instanceof IncognitoActivity)
      dialog.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
    dialog.show();
    return dialog;
  }

  private void saveLink(Tabs.Page page, boolean bookmark) {
    if (secret || page.url.isEmpty()) {
      notice(tr("Open a page first.", "請先開啟網頁。"));
      return;
    }
    try {
      library.change(bookmark ? "bookmark" : "tab", page.url, page.label(zh), false);
      notice(bookmark ? tr("Bookmark saved", "已儲存書籤")
                      : tr("Link saved. Open Library to sync.", "已儲存連結，打開書籤同步。"));
    } catch (Exception e) {
      notice(tr("Could not save the page.", "未能儲存網頁。"));
    }
  }

  private void more() {
    Tabs.Page p = tabs.active();
    LinkedHashMap<String, Runnable> actions = new LinkedHashMap<>();
    if (!secret) {
      actions.put(tr("Save bookmark", "加入書籤"), () -> saveLink(p, true));
      actions.put(tr("Send to shared tabs", "加入共享分頁"), () -> saveLink(p, false));
      actions.put(tr("Copy link", "複製連結"), () -> {
        if (p.url.isEmpty())
          notice(tr("Open a page first.", "請先開啟網頁。"));
        else
          getSystemService(android.content.ClipboardManager.class)
              .setPrimaryClip(ClipData.newPlainText(p.label(zh), p.url));
      });
      actions.put(tr("Tab groups", "分頁群組"), this::tabsDialog);
      actions.put(tr("Save this group", "儲存群組"), () -> nameDialog(1));
    }
    actions.put(tr("Full screen", "全螢幕"), () -> setFullPage(true));
    actions.put(tr("Close tab", "關閉分頁"), () -> {
      if (secret && tabs.open.size() == 1) {
        finish();
        return;
      }
      remember();
      tabs.close(p);
      display();
    });
    actions.put(tr("Music player", "音樂播放器"), audio::showMusic);
    actions.put(tr("Video volume", "影片音量"), () -> audio.showVolume(browser));
    if (secret)
      actions.put(tr("End Incognito", "結束無痕模式"), this::finish);
    else if (Build.VERSION.SDK_INT >= 28)
      actions.put(tr("Incognito", "無痕模式"), () ->
          startActivityForResult(new Intent(this, IncognitoActivity.class)
              .putExtra("provider", home.engine), IncognitoActivity.REQUEST));
    actions.put(tr("Search engine", "搜尋器"), home::chooseEngine);
    if (!secret)
      actions.put(tr("Add to home", "加到首頁"), () -> home.edit(-1, p.url));
    String[] labels = actions.keySet().toArray(new String[0]);
    showDialog(this, new AlertDialog.Builder(this)
        .setTitle(secret ? tr("Incognito", "無痕模式") : p.label(zh))
        .setItems(labels, (d, n) -> actions.get(labels[n]).run()));
  }

  @Override
  protected void onActivityResult(int request, int result, Intent data) {
    super.onActivityResult(request, result, data);
    if (result != RESULT_OK)
      return;
    if (request == IncognitoActivity.REQUEST && !secret)
      IncognitoActivity.ended(this, data);
    if (request == AudioTools.REQUEST && audio != null)
      audio.picked(data);
  }

  private void tabsDialog() {
    remember();
    if (secret) {
      String[] labels = new String[tabs.open.size()];
      for (int i = 0; i < labels.length; i++)
        labels[i] = tabs.open.get(i).label(zh);
      showDialog(this, new AlertDialog.Builder(this)
          .setTitle(tr("Incognito tabs", "無痕分頁"))
          .setItems(labels, (d, n) -> {
            if (tabs.index != n) {
              tabs.index = n;
              display();
            }
          }).setPositiveButton(tr("New tab", "新分頁"), (d, i) -> add(null)));
      return;
    }
    ScrollView scroll = new ScrollView(this);
    LinearLayout list = row(true);
    list.setPadding(dp(16), dp(12), dp(16), dp(8));
    scroll.addView(list);
    AlertDialog dlg = new AlertDialog.Builder(this)
                          .setTitle(tr("Tabs & groups", "分頁及群組"))
                          .setView(scroll)
                          .setNegativeButton(android.R.string.cancel, null)
                          .setPositiveButton(tr("New tab", "新分頁"), (d, i) -> add(null))
                          .create();
    LinearLayout controls = row(false);
    String g = tr("New group", "新群組"), s = tr("Save group", "儲存群組");
    controls.addView(button(g, g, 14, MINT, v -> {
      dlg.dismiss();
      nameDialog(0);
    }), flex(dp(46)));
    gap(controls, 10);
    controls.addView(button(s, s, 14, SURFACE, v -> {
      dlg.dismiss();
      nameDialog(1);
    }), flex(dp(46)));
    list.addView(controls, -1, -2);
    space(list, 16);
    for (String title : tabs.groups()) {
      LinearLayout top = row(false);
      TextView label = label(title + "    " + tabs.count(title), 14, MINT, true);
      label.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
      top.addView(label, flex(dp(44)));
      if (!title.equals(tabs.active().group)) {
        String move = tr("Move here", "移到呢度");
        top.addView(button(move, move, 13, 0, v -> {
          tabs.active().group = title;
          tabs.persist();
          dlg.dismiss();
          display();
        }), dp(83), dp(44));
      }
      top.addView(button("•••", tr("Manage group", "管理群組"), 15, 0, v -> {
        dlg.dismiss();
        new AlertDialog.Builder(this)
            .setTitle(title)
            .setItems(new String[] {tr("New tab here", "喺呢個群組新增分頁"),
                          tr("Close group", "關閉群組")},
                (d, n) -> {
                  if (n == 0) {
                    tabs.add(title);
                    display();
                  } else
                    confirm(tr("Close group?", "關閉群組？"), () -> {
                      tabs.closeGroup(title);
                      display();
                    });
                })
            .show();
      }), dp(46), dp(44));
      list.addView(top, -1, -2);
      for (Tabs.Page item : tabs.open) {
        if (!item.group.equals(title))
          continue;
        LinearLayout line = row(false);
        TextView select = button(
            item.label(zh), item.label(zh), 14, item == tabs.active() ? 0xff275441 : SURFACE, v -> {
              dlg.dismiss();
              if (item != tabs.active()) {
                tabs.index = tabs.open.indexOf(item);
                display();
              }
            });
        select.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        select.setPadding(dp(14), 0, dp(8), 0);
        line.addView(select, flex(dp(48)));
        line.addView(button("×", tr("Close tab", "關閉分頁"), 22, 0, v -> {
          boolean active = item == tabs.active();
          tabs.close(item);
          dlg.dismiss();
          if (active)
            display();
          else
            switcher.setText(String.valueOf(tabs.count(tabs.active().group)));
          tabsDialog();
        }), dp(46), dp(48));
        list.addView(line, -1, -2);
        space(list, 5);
      }
    }
    if (!tabs.saved.isEmpty()) {
      space(list, 14);
      TextView saved = label(tr("Saved groups", "已儲存群組"), 16, MINT, true);
      saved.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
      list.addView(saved, -1, dp(48));
      for (JSONObject group : tabs.saved) {
        LinearLayout line = row(false);
        String savedName =
            group.optString("name") + "    ·    " + group.optJSONArray("tabs").length();
        line.addView(button(savedName, savedName, 14, SURFACE, v -> {
          try {
            tabs.reopen(group);
            dlg.dismiss();
            display();
          } catch (Exception e) {
            notice(tr("Couldn't open that group.", "無法開啟呢個群組。"));
          }
        }), flex(dp(48)));
        line.addView(button("×", tr("Delete saved group", "刪除已儲存群組"), 22, 0,
                         v
                         -> confirm(tr("Delete saved group?", "刪除已儲存群組？"),
                             () -> {
                               try {
                                 tabs.deleteSaved(group);
                               } catch (Exception e) {
                                 notice(tr("Could not delete that group.", "未能刪除群組。"));
                               }
                               dlg.dismiss();
                               tabsDialog();
                             })),
            dp(46), dp(48));
        list.addView(line);
        space(list, 5);
      }
    }
    dlg.show();
  }
  private void nameDialog(int op) {
    remember();
    EditText name = new EditText(this);
    name.setSingleLine(true);
    name.setFilters(new InputFilter[] {new InputFilter.LengthFilter(36)});
    name.setHint(tr("Group name", "群組名稱"));
    if (op == 1)
      name.setText(tabs.active().group);
    LinearLayout form = row(true);
    form.setPadding(dp(20), dp(10), dp(20), dp(5));
    form.addView(name, -1, dp(56));
    AlertDialog dialog =
        new AlertDialog.Builder(this)
            .setTitle(op == 0 ? tr("New group", "新群組") : tr("Save group", "儲存群組"))
            .setView(form)
            .setPositiveButton(op == 0 ? tr("Create", "建立") : tr("Save", "儲存"), null)
            .setNegativeButton(android.R.string.cancel, null)
            .create();
    dialog.setOnShowListener(
        tmp -> dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
          String group = Library.clean(name.getText().toString().trim());
          if (group.isEmpty() || (op == 0 && tabs.groups().contains(group))) {
            name.setError(tr("Choose a unique name.", "請輸入未用過嘅名稱。"));
            return;
          }
          if (op == 0) {
            tabs.add(group);
            dialog.dismiss();
            display();
            focus();
          } else {
            try {
              if (!tabs.snapshot(group)) {
                name.setError(tr("Open a page first.", "請先開啟網頁。"));
                return;
              }
              dialog.dismiss();
              notice(tr("Group saved", "已儲存群組"));
            } catch (Exception e) {
              notice(tr("Couldn't save group.", "未能儲存群組。"));
            }
          }
        }));
    dialog.show();
  }
  private void confirm(String prompt, Runnable done) {
    new AlertDialog.Builder(this)
        .setTitle(prompt)
        .setNegativeButton(android.R.string.cancel, null)
        .setPositiveButton(android.R.string.ok, (d, i) -> done.run())
        .show();
  }
  private void back(boolean leave) {
    if (movie != null)
      hideMovie();
    else if (fullPage)
      setFullPage(false);
    else if (address.hasFocus()) {
      address.setText(tabs.active().url);
      keyboardOff();
    } else if (browser != null && browser.canGoBack())
      browser.goBack();
    else if (tabs.active().opener != null)
      closeChild(tabs.active());
    else if (secret && leave)
      finish();
    else if (leave) {
      remember();
      moveTaskToBack(true);
    }
  }
  @Override
  public void onBackPressed() {
    if (tabs == null)
      super.onBackPressed();
    else
      back(true);
  }
  @Override
  protected void onPause() {
    remember();
    if (browser != null)
      browser.onPause();
    parents.pause();
    super.onPause();
  }
  @Override
  protected void onResume() {
    super.onResume();
    if (tabs != null && !secret) {
      try {
        Tabs restored = new Tabs(this);
        tabs.saved.clear();
        tabs.saved.addAll(restored.saved);
      } catch (Exception e) {
        notice(tr("Could not refresh saved groups.", "未能更新已儲存嘅群組。"));
      }
    }
    if (browser != null)
      browser.onResume();
    parents.resume();
  }
  @Override
  protected void onDestroy() {
    if (secret && browser != null) {
      // This WebView belongs to the dedicated process and its disposable suffix.
      browser.clearHistory();
      browser.clearCache(true);
      WebStorage.getInstance().deleteAllData();
      CookieManager.getInstance().removeAllCookies(null);
    }
    if (audio != null)
      audio.dispose();
    dispose();
    parents.clear();
    super.onDestroy();
  }
}
