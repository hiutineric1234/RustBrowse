package app.sable.companion;

import android.app.Application;
import android.content.Context;
import android.content.Intent;
import android.os.Binder;
import android.os.Build;
import android.os.IBinder;
import android.os.RemoteException;
import android.os.Bundle;
import android.os.Process;
import android.view.WindowManager;
import android.webkit.WebView;
import java.io.File;
import java.io.IOException;
import java.nio.file.*;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.UUID;

/** One isolated WebView process and a fresh data directory per private window. */
public final class IncognitoActivity extends BrowserActivity {
  static final int REQUEST = 391;
  private static final String PREFIX = "sableprivate_";
  private String suffix;
  private boolean isolated;

  @Override
  protected void onCreate(Bundle unused) {
    getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
    if (Build.VERSION.SDK_INT >= 28
        && (getPackageName() + ":incognito").equals(Application.getProcessName())) {
      isolated = true;
      suffix = PREFIX + UUID.randomUUID().toString().replace("-", "");
      try {
        // This must precede even CookieManager.getInstance().
        WebView.setDataDirectorySuffix(suffix);
        Bundle result = new Bundle();
        result.putString("session", suffix);
        result.putBinder("lifetime", new Binder());
        setResult(RESULT_OK, new Intent().putExtras(result));
        clean(getApplicationContext(), null, suffix);
      } catch (RuntimeException e) {
        suffix = null;
      }
    }
    super.onCreate(null);
  }

  boolean ready() {
    return isolated && suffix != null;
  }

  @Override
  protected void onDestroy() {
    super.onDestroy();
    // A WebView data directory suffix is immutable for the life of a process.
    // Retire this dedicated process only. The browser process owns the task.
    if (isolated && Build.VERSION.SDK_INT >= 28
        && (getPackageName() + ":incognito").equals(Application.getProcessName()))
      Process.killProcess(Process.myPid());
  }

  static void ended(Context context, Intent result) {
    String name = result == null ? null : result.getStringExtra("session");
    if (name == null || !name.matches(PREFIX + "[a-f0-9]{32}"))
      return;
    Context app = context.getApplicationContext();
    IBinder child = result.getExtras().getBinder("lifetime");
    if (child != null) {
      // Wait for the dedicated process to release its WebView directory.
      // An activity result can arrive before or after the child exits.
      try {
        child.linkToDeath(() -> clean(app, name, null), 0);
        return;
      } catch (RemoteException alreadyEnded) {
        // Its files can be removed now.
      }
    }
    clean(app, name, null);
  }

  private static void clean(Context context, String ended, String current) {
    new Thread(() -> {
      // After an abrupt shutdown, discard only old private WebView directories
      // on the next private launch. Never touch app_webview or shared prefs.
      for (File root : new File[] {context.getDataDir(), context.getCacheDir()}) {
        File[] files = root.listFiles();
        if (files == null)
          continue;
        for (File file : files) {
          String name = file.getName();
          // Android releases vary in the WebView prefix's capitalization.
          // Keep the app-specific, random suffix match exact for both roots.
          if (!name.matches("(?i:(?:app_)?webview_)" + PREFIX + "[a-f0-9]{32}")
              || (current != null && name.endsWith(current))
              || (ended != null && !name.endsWith(ended)))
            continue;
          try {
            if (!file.getCanonicalFile().getParentFile().equals(root.getCanonicalFile())
                || Files.isSymbolicLink(file.toPath()))
              continue;
            Files.walkFileTree(file.toPath(), new SimpleFileVisitor<Path>() {
              @Override public FileVisitResult visitFile(Path f, BasicFileAttributes attrs)
                  throws IOException {
                Files.deleteIfExists(f);
                return FileVisitResult.CONTINUE;
              }
              @Override public FileVisitResult postVisitDirectory(Path dir, IOException err)
                  throws IOException {
                if (err == null)
                  Files.deleteIfExists(dir);
                return FileVisitResult.CONTINUE;
              }
            });
          } catch (IOException | SecurityException ignored) {
            // A later private process can retry. No session ever reuses this suffix.
          }
        }
      }
    }, "private-cleanup").start();
  }
}
