package app.sable.companion;

import android.app.*;
import android.content.res.ColorStateList;
import android.database.Cursor;
import android.graphics.drawable.RippleDrawable;
import android.provider.OpenableColumns;
import android.content.*;
import android.media.*;
import android.media.audiofx.*;
import android.net.Uri;
import android.view.*;
import android.webkit.WebView;
import android.widget.*;
import java.io.*;
import java.util.ArrayList;

/** Local playback and explicit, document-scoped Web Audio controls. */
final class AudioTools {
  static final int REQUEST = 392;
  private static final int UNITY = 100, MAXIMUM = 500;
  private final Activity context;
  private final boolean zh;
  private final ArrayList<Uri> queue = new ArrayList<>();
  private final AudioManager manager;
  private final AudioAttributes media = new AudioAttributes.Builder()
      .setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
      .build();
  private final AudioFocusRequest focus;
  private MediaPlayer player;
  private LoudnessEnhancer effect;
  private boolean prepared, playing, focused, amplifyMusic, amplifyPage;
  private int index, music = UNITY, page = UNITY, requestId;
  private AlertDialog playerDialog, pageDialog;
  private TextView track, message;
  private Button play;
  private SeekBar musicBar;
  private String script, trackName = "";

  AudioTools(Activity activity, boolean zh) {
    context = activity;
    this.zh = zh;
    manager = context.getSystemService(AudioManager.class);
    focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(media)
        .setOnAudioFocusChangeListener(change -> {
          if (change < 0 && playing)
            pause();
        }).build();
  }

  private String tr(String en, String tc) {
    return zh ? tc : en;
  }
  private void notice(String text) {
    Toast.makeText(context, text, Toast.LENGTH_SHORT).show();
  }
  private LinearLayout box(boolean vertical) {
    LinearLayout view = new LinearLayout(context);
    view.setOrientation(vertical ? LinearLayout.VERTICAL : LinearLayout.HORIZONTAL);
    if (vertical) {
      int edge = Math.round(20 * context.getResources().getDisplayMetrics().density);
      view.setPadding(edge, edge / 2, edge, edge / 2);
    }
    return view;
  }
  private int dp(float size) {
    return Math.round(context.getResources().getDisplayMetrics().density * size);
  }
  private Button button(LinearLayout row, String label, Runnable action) {
    Button b = new Button(context);
    b.setText(label);
    b.setAllCaps(false);
    b.setMinWidth(0);
    b.setMinimumWidth(0);
    b.setTextSize(14);
    b.setPadding(dp(2), dp(4), dp(2), dp(4));
    b.setTextColor(BrowserActivity.FG);
    b.setBackground(new RippleDrawable(ColorStateList.valueOf(0x559fe6c7),
        Glass.surface(context, 0xff23363b, 12), Glass.surface(context, -1, 12)));
    b.setOnClickListener(v -> action.run());
    LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, -2, 1);
    params.setMargins(dp(3),dp(3),dp(3),dp(3));
    row.addView(b, params);
    return b;
  }
  private AlertDialog popup(String name, LinearLayout contents) {
    ScrollView scroll = new ScrollView(context);
    scroll.addView(contents);
    return BrowserActivity.showDialog(context, new AlertDialog.Builder(context).setTitle(name)
        .setView(scroll).setPositiveButton(tr("Done", "完成"), null));
  }

  private void pick() {
    Intent open = new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("audio/*")
        .addCategory(Intent.CATEGORY_OPENABLE).putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        .putExtra(Intent.EXTRA_LOCAL_ONLY, true);
    try {
      context.startActivityForResult(open, REQUEST);
    } catch (ActivityNotFoundException e) {
      notice(tr("No file picker available.", "無法開啟檔案選擇器。"));
    }
  }
  private static void add(ArrayList<Uri> list, Uri uri) {
    if (uri != null && ContentResolver.SCHEME_CONTENT.equals(uri.getScheme())
        && !list.contains(uri))
      list.add(uri);
  }
  void picked(Intent intent) {
    if (intent == null)
      return;
    ArrayList<Uri> items = new ArrayList<>();
    add(items, intent.getData());
    ClipData selection = intent.getClipData();
    if (selection != null)
      for (int i = 0; i < selection.getItemCount(); i++)
        add(items, selection.getItemAt(i).getUri());
    if (items.isEmpty())
      return;
    queue.clear();
    queue.addAll(items);
    load(0);
  }

  private void update() {
    if (track == null)
      return;
    String info = tr("Choose audio files from this device.", "選取裝置上的音樂檔案。");
    if (!queue.isEmpty()) {
      info = (index + 1) + " / " + queue.size() + "   " + trackName;
    }
    track.setText(info);
    play.setText(playing ? tr("Pause", "暫停") : tr("Play", "播放"));
  }
  private void release() {
    if (focused)
      manager.abandonAudioFocusRequest(focus);
    focused = false;
    prepared = playing = false;
    if (effect != null)
      effect.release();
    effect = null;
    if (player != null)
      player.release();
    player = null;
    update();
  }
  private void failed() {
    release();
    notice(tr("Could not play this track.", "無法播放此音樂。"));
  }
  private void load(int requested) {
    if (queue.isEmpty())
      return;
    // A replacement queue can be shorter than the one currently playing.
    index = Math.floorMod(requested, queue.size());
    trackName = tr("Audio", "音樂");
    release();
    try {
      player = new MediaPlayer();
      title(player, queue.get(index));
      player.setAudioAttributes(media);
      player.setOnErrorListener((mp, what, extra) -> {
        if (mp == player)
          failed();
        return true;
      });
      player.setOnPreparedListener(mp -> {
        if (mp == player) {
          prepared = true;
          adjust();
          start();
        }
      });
      player.setOnCompletionListener(mp -> {
        if (mp != player)
          return;
        if (index + 1 < queue.size())
          load(index + 1);
        else
          release();
      });
      player.setDataSource(context, queue.get(index));
      player.prepareAsync();
    } catch (IOException | RuntimeException e) {
      failed();
    }
  }
  private void title(MediaPlayer current, Uri uri) {
    // Some providers expose opaque content IDs. Query just the display name
    // off the main thread, and discard it when playback has moved on.
    new Thread(() -> {
      String[] columns = {OpenableColumns.DISPLAY_NAME};
      try (Cursor data = context.getContentResolver().query(uri, columns, null, null, null)) {
        if (data == null || !data.moveToFirst() || data.isNull(0))
          return;
        String name = Library.clean(data.getString(0));
        context.runOnUiThread(() -> {
          if (player == current && !name.isEmpty()) {
            trackName = name;
            update();
          }
        });
      } catch (RuntimeException ignored) {
        // A name is optional for playback.
      }
    }, "sable-track-name").start();
  }

  private void start() {
    if (!prepared)
      return;
    focused = manager.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
    if (!focused) {
      notice(tr("Audio focus unavailable.", "音訊暫時無法使用。"));
      return;
    }
    try {
      player.start();
      playing = true;
      update();
    } catch (IllegalStateException e) {
      failed();
    }
  }
  private void pause() {
    if (!playing)
      return;
    try {
      player.pause();
      playing = false;
      if (focused)
        manager.abandonAudioFocusRequest(focus);
      focused = false;
      update();
    } catch (IllegalStateException e) {
      failed();
    }
  }
  private void toggle() {
    if (queue.isEmpty())
      pick();
    else if (player == null)
      load(index);
    else if (playing)
      pause();
    else
      start();
  }
  private void seek(int delta) {
    if (!prepared)
      return;
    try {
      player.seekTo(Math.max(0, Math.min((long) player.getDuration(),
          (long) player.getCurrentPosition() + delta)), MediaPlayer.SEEK_CLOSEST);
    } catch (IllegalStateException e) {
      failed();
    }
  }

  private void adjust() {
    if (!prepared)
      return;
    try {
      if (music > UNITY) {
        int session = player.getAudioSessionId();
        if (session <= 0)
          throw new UnsupportedOperationException();
        if (effect == null)
          effect = new LoudnessEnhancer(session);
        // AudioEffect uses millibels. Convert from an amplitude ratio.
        effect.setTargetGain((int) Math.round(2000 * Math.log10(music / (double) UNITY)));
        if (effect.setEnabled(true) != AudioEffect.SUCCESS)
          throw new UnsupportedOperationException();
      } else if (effect != null) {
        effect.release();
        effect = null;
      }
    } catch (RuntimeException unavailable) {
      if (effect != null)
        effect.release();
      effect = null;
      music = Math.min(music, UNITY);
      if (musicBar != null)
        musicBar.setProgress(music);
      notice(tr("Boost unavailable for this audio session.", "裝置暫時無法放大音量。"));
    }
    float gain = Math.min(1f, music / (float) UNITY);
    player.setVolume(gain, gain);
  }

  void showMusic() {
    if (playerDialog != null)
      return;
    LinearLayout main = box(true);
    track = new TextView(context);
    track.setMaxLines(2);
    track.setTextSize(16);
    track.setTextColor(BrowserActivity.MINT);
    track.setPadding(dp(4), 0, dp(4), dp(9));
    main.addView(track);
    LinearLayout files = box(false);
    button(files, tr("Open files", "開啟檔案"), this::pick);
    button(files, tr("Clear", "清除"), () -> {
      queue.clear();
      trackName = "";
      index = 0;
      release();
    });
    main.addView(files);
    LinearLayout controls = box(false);
    button(controls, tr("Previous", "上一首"), () -> load(index - 1));
    play = button(controls, "", this::toggle);
    play.setTextColor(BrowserActivity.MINT);
    button(controls, tr("Next", "下一首"), () -> load(index + 1));
    main.addView(controls);
    LinearLayout seek = box(false);
    button(seek, "−10 s", () -> seek(-10000));
    button(seek, "+10 s", () -> seek(10000));
    main.addView(seek);
    slider(main, true, null);
    update();
    playerDialog = popup(tr("Music player", "音樂播放器"), main);
    playerDialog.setOnDismissListener(d -> {
      playerDialog = null;
      track = null;
      play = null;
      musicBar = null;
    });
  }

  void showVolume(WebView browser) {
    if (pageDialog != null)
      return;
    LinearLayout main = box(true);
    slider(main, false, browser);
    message = new TextView(context);
    message.setText(browser == null
        ? tr("Open a page with audio or video first.", "請先打開有聲音或影片嘅網頁。")
        : tr("Start playback before changing the level.", "先播放影片或聲音，再調整音量。"));
    main.addView(message);
    pageDialog = popup(tr("Video volume", "影片音量"), main);
    pageDialog.setOnDismissListener(d -> {
      pageDialog = null;
      message = null;
    });
  }

  private void slider(LinearLayout pane, boolean local, WebView web) {
    CheckBox opt = new CheckBox(context);
    opt.setText(tr("Allow boost up to 500%", "允許放大至 500%"));
    opt.setChecked(local ? amplifyMusic : amplifyPage);
    TextView level = new TextView(context);
    level.setGravity(Gravity.CENTER);
    level.setTextSize(24);
    level.setTextColor(BrowserActivity.MINT);
    level.setPadding(0, dp(8), 0, dp(5));
    SeekBar bar = new SeekBar(context);
    if (local)
      musicBar = bar;
    bar.setMax(opt.isChecked() ? MAXIMUM : UNITY);
    bar.setProgress(local ? music : page);
    bar.setContentDescription(tr("Volume", "音量"));
    level.setText(bar.getProgress() + "%");
    opt.setEnabled(local || web != null);
    bar.setEnabled(local || web != null);
    Runnable commit = () -> {
      if (local) {
        music = bar.getProgress();
        adjust();
      } else if (web != null) {
        apply(web, bar, bar.getProgress(), ++requestId);
      }
    };
    bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
      private boolean tracking;
      @Override public void onProgressChanged(SeekBar b, int value, boolean user) {
        level.setText(value + "%");
        if (user && !tracking)
          commit.run();
      }
      @Override public void onStartTrackingTouch(SeekBar b) {
        tracking = true;
      }
      @Override public void onStopTrackingTouch(SeekBar b) {
        tracking = false;
        commit.run();
      }
    });
    opt.setOnCheckedChangeListener((v, enabled) -> {
      if (local)
        amplifyMusic = enabled;
      else
        amplifyPage = enabled;
      bar.setMax(enabled ? MAXIMUM : UNITY);
      level.setText(bar.getProgress() + "%");
      if (!enabled)
        commit.run();
    });
    pane.addView(level);
    pane.addView(bar);
    pane.addView(opt);
    TextView caution = new TextView(context);
    caution.setText(tr("Start low. Boost may distort loud sounds.", "由低音量開始，放大可能會失真。"));
    caution.setPadding(dp(4), 0, dp(4), dp(10));
    pane.addView(caution);
    LinearLayout reset = box(false);
    button(reset, tr("Reset to 100%", "重設至 100%"), () -> {
      bar.setProgress(UNITY);
      if (opt.isChecked())
        opt.setChecked(false);
      else
        commit.run();
    });
    pane.addView(reset);
  }

  private void apply(WebView web, SeekBar bar, int value, int generation) {
    if (script == null) {
      try (BufferedReader in = new BufferedReader(
          new InputStreamReader(context.getAssets().open("volume.js"), "UTF-8"))) {
        StringBuilder source = new StringBuilder();
        String line;
        while ((line = in.readLine()) != null)
          source.append(line).append('\n');
        script = source.toString();
      } catch (IOException e) {
        bar.setProgress(page);
        notice(tr("Audio controls unavailable.", "暫時無法調整音量。"));
        return;
      }
    }
    int percent = Math.min(amplifyPage ? MAXIMUM : UNITY, Math.max(0, value));
    web.evaluateJavascript(script.replace("__SABLE_GAIN__", Integer.toString(percent)), result -> {
      if (generation != requestId)
        return;
      String status;
      if ("1".equals(result)) {
        page = percent;
        status = tr("Applied to this page.", "已套用至目前網頁。");
      } else if ("-2".equals(result)) {
        status = tr("Tap the page to allow sound, then try again.", "請先點擊網頁允許播放，再試一次。");
      } else if ("-1".equals(result)) {
        status = tr("This player doesn't support volume adjustment.", "此播放器不支援調整音量。");
      } else {
        status = tr("No compatible media found.", "未搵到支援嘅影音。");
      }
      bar.setProgress(page);
      if (message != null)
        message.setText(status);
    });
  }

  void resetPage() {
    requestId++;
    page = UNITY;
    amplifyPage = false;
    if (pageDialog != null)
      pageDialog.dismiss();
  }
  void dispose() {
    if (playerDialog != null)
      playerDialog.dismiss();
    queue.clear();
    release();
  }
}
