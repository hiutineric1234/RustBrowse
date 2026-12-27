package app.sable.companion;

import android.app.*;
import android.content.*;
import android.text.*;
import android.view.*;
import android.widget.*;
import java.net.URLEncoder;
import java.util.ArrayList;
import java.util.Collections;
import org.json.*;

/** Local browser choices. They are separate from the QR library and transfer archive. */
final class HomeOptions {
  static final String[] ENGINES = {"Google", "DuckDuckGo", "Bing", "Brave Search"};
  private static final String[] QUERIES = {"https://www.google.com/search?q=",
      "https://duckduckgo.com/?q=", "https://www.bing.com/search?q=",
      "https://search.brave.com/search?q="};
  final ArrayList<String[]> sites = new ArrayList<>();
  private final SharedPreferences preferences;
  private final Activity context;
  private final boolean zh;
  private final Runnable changed;
  int engine;

  HomeOptions(Activity ctx, boolean zh, boolean ephemeral, Runnable changed) {
    this.context = ctx;
    this.zh = zh;
    this.changed = changed;
    preferences = ephemeral ? null : ctx.getSharedPreferences("home", Context.MODE_PRIVATE);
    int choice = ephemeral ? ctx.getIntent().getIntExtra("provider", 0) : preferences.getInt("provider", 0);
    engine = choice >= 0 && choice < ENGINES.length ? choice : 0;
    if (ephemeral)
      return;
    String raw = preferences.getString("sites", null);
    if (raw == null) {
      sites.add(new String[] {"YouTube", "https://www.youtube.com/"});
      sites.add(new String[] {"Wikipedia", "https://en.wikipedia.org/"});
      sites.add(new String[] {"GitHub", "https://github.com/"});
      sites.add(new String[] {"ChatGPT", "https://chatgpt.com/"});
    } else {
      try {
        JSONArray items = new JSONArray(raw);
        for (int i = 0; i < items.length(); i++) {
          JSONArray site = items.getJSONArray(i);
          if (Library.valid(site.getString(1)))
            sites.add(new String[] {site.getString(0), site.getString(1)});
        }
      } catch (JSONException ignored) {
        // Leave the stored preferences intact if an older build cannot read them.
      }
    }
  }

  String search(String words) throws Exception {
    return QUERIES[engine] + URLEncoder.encode(words, "UTF-8");
  }

  void chooseEngine() {
    BrowserActivity.showDialog(context, new AlertDialog.Builder(context).setTitle(zh ? "搜尋器" : "Search engine")
        .setSingleChoiceItems(ENGINES, engine, (d, n) -> {
          engine = n;
          if (preferences != null)
            preferences.edit().putInt("provider", engine).apply();
          d.dismiss();
          changed.run();
        }).setNegativeButton(android.R.string.cancel, null));
  }

  private void save() {
    if (preferences == null)
      return;
    JSONArray items = new JSONArray();
    for (String[] site : sites)
      items.put(new JSONArray().put(site[0]).put(site[1]));
    preferences.edit().putString("sites", items.toString()).apply();
    changed.run();
  }

  void actions(int i) {
    if (preferences == null || i < 0 || i >= sites.size())
      return;
    new AlertDialog.Builder(context).setTitle(sites.get(i)[0])
        .setItems(zh ? new String[] {"編輯", "向前移", "向後移", "移除"}
                     : new String[] {"Edit", "Move earlier", "Move later", "Remove"},
            (d, n) -> {
              if (n == 0) {
                edit(i, "");
              } else if (n == 3) {
                new AlertDialog.Builder(context)
                    .setMessage(zh ? "從首頁移除捷徑？" : "Remove this home shortcut?")
                    .setPositiveButton(android.R.string.ok, (dialog, answer) -> {
                      sites.remove(i);
                      save();
                    }).setNegativeButton(android.R.string.cancel, null).show();
              } else {
                int other = i + (n == 1 ? -1 : 1);
                if (other >= 0 && other < sites.size()) {
                  Collections.swap(sites, i, other);
                  save();
                }
              }
            }).show();
  }

  void edit(int index, String current) {
    if (preferences == null)
      return;
    LinearLayout form = new LinearLayout(context);
    form.setOrientation(LinearLayout.VERTICAL);
    int pad = Math.round(18 * context.getResources().getDisplayMetrics().density);
    form.setPadding(pad, pad / 2, pad, 0);
    EditText url = new EditText(context);
    url.setHint(zh ? "網址" : "Website address");
    url.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
    url.setSingleLine();
    url.setFilters(new InputFilter[] {new InputFilter.LengthFilter(4096)});
    url.setText(index < 0 ? current : sites.get(index)[1]);
    EditText name = new EditText(context);
    name.setSingleLine();
    name.setHint(zh ? "名稱（可選）" : "Name (optional)");
    name.setFilters(new InputFilter[] {new InputFilter.LengthFilter(48)});
    if (index >= 0)
      name.setText(sites.get(index)[0]);
    form.addView(url);
    form.addView(name);
    AlertDialog dlg = new AlertDialog.Builder(context)
        .setTitle(index < 0 ? (zh ? "新增網站" : "Add site") : (zh ? "編輯捷徑" : "Edit shortcut"))
        .setView(form).setPositiveButton(android.R.string.ok, null)
        .setNegativeButton(android.R.string.cancel, null).show();
    dlg.getButton(DialogInterface.BUTTON_POSITIVE).setOnClickListener(v -> {
      try {
        String link = Library.normalize(url.getText().toString());
        String label = Library.clean(name.getText().toString().trim());
        for (int i = 0; i < sites.size(); i++) {
          if (i != index && sites.get(i)[1].equals(link)) {
            url.setError(zh ? "此網站已在首頁" : "Already on your home page");
            return;
          }
        }
        String[] site = {label.isEmpty() ? Library.host(link) : label, link};
        if (index < 0)
          sites.add(site);
        else
          sites.set(index, site);
        dlg.dismiss();
        save();
      } catch (Exception e) {
        url.setError(zh ? "請輸入有效網址" : "Enter a valid web address");
      }
    });
  }
}
