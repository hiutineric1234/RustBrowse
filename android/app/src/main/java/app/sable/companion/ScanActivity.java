package app.sable.companion;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.graphics.*;
import android.hardware.Camera;
import android.os.Bundle;
import android.view.*;
import android.widget.*;
import com.google.zxing.*;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;
import java.util.Locale;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicBoolean;

@SuppressWarnings("deprecation")
public final class ScanActivity extends Activity implements TextureView.SurfaceTextureListener {
  private final ExecutorService worker = Executors.newSingleThreadExecutor();
  private final AtomicBoolean reading = new AtomicBoolean();
  private Camera camera;
  private TextureView preview;
  private boolean active, zh;
  private int dp(int x) {
    return Math.round(x * getResources().getDisplayMetrics().density);
  }
  @Override
  protected void onCreate(Bundle b) {
    super.onCreate(b);
    zh = Locale.getDefault().getLanguage().equals("zh");
    FrameLayout layout = new FrameLayout(this);
    layout.setBackgroundColor(Color.BLACK);
    preview = new TextureView(this);
    preview.setSurfaceTextureListener(this);
    layout.addView(preview);
    layout.addView(new Finder(this));
    TextView hint = new TextView(this);
    hint.setText(zh ? "電腦打開 Sable → Sync\n掃描畫面上嘅 QR 碼"
                    : "Open Sync in Sable on your PC\nScan the code on your screen");
    hint.setTextColor(Color.WHITE);
    hint.setTextSize(18);
    hint.setGravity(Gravity.CENTER);
    FrameLayout.LayoutParams top = new FrameLayout.LayoutParams(-1, -2, Gravity.TOP);
    top.topMargin = dp(66);
    layout.addView(hint, top);
    Button close = new Button(this);
    close.setText(zh ? "取消" : "Cancel");
    close.setOnClickListener(v -> finish());
    FrameLayout.LayoutParams bottom =
        new FrameLayout.LayoutParams(dp(152), dp(56), Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
    bottom.bottomMargin = dp(52);
    layout.addView(close, bottom);
    setContentView(layout);
  }
  @Override
  protected void onResume() {
    super.onResume();
    active = true;
    if (preview.isAvailable())
      start();
  }
  @Override
  protected void onPause() {
    active = false;
    stop();
    super.onPause();
  }
  @Override
  protected void onDestroy() {
    worker.shutdownNow();
    super.onDestroy();
  }
  private void stop() {
    if (camera == null)
      return;
    try {
      camera.setPreviewCallback(null);
      camera.stopPreview();
    } finally {
      camera.release();
      camera = null;
    }
  }
  private void start() {
    if (!active || camera != null)
      return;
    try {
      camera = Camera.open();
      Camera.Parameters p = camera.getParameters();
      Camera.Size best = null;
      for (Camera.Size s : p.getSupportedPreviewSizes())
        if (s.width <= 1280 && (best == null || s.width > best.width))
          best = s;
      if (best != null)
        p.setPreviewSize(best.width, best.height);
      p.setPreviewFormat(ImageFormat.NV21);
      if (p.getSupportedFocusModes().contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE))
        p.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE);
      camera.setParameters(p);
      int rotation = getWindowManager().getDefaultDisplay().getRotation() * 90;
      Camera.CameraInfo info = new Camera.CameraInfo();
      Camera.getCameraInfo(0, info);
      int degrees = (info.orientation + 360 - rotation) % 360;
      camera.setDisplayOrientation(degrees);
      Camera.Size size = camera.getParameters().getPreviewSize();
      fit(size, degrees);
      camera.setPreviewTexture(preview.getSurfaceTexture());
      camera.startPreview();
      camera.setPreviewCallback((bytes, cam) -> {
        if (bytes == null || !reading.compareAndSet(false, true))
          return;
        worker.execute(() -> {
          try {
            PlanarYUVLuminanceSource frame = new PlanarYUVLuminanceSource(
                bytes, size.width, size.height, 0, 0, size.width, size.height, false);
            Result result = new QRCodeReader().decode(new BinaryBitmap(new HybridBinarizer(frame)));
            String code = result.getText();
            if (code.length() <= 200 && code.startsWith("SABLE1|"))
              runOnUiThread(() -> {
                if (!active)
                  return;
                active = false;
                setResult(RESULT_OK, new Intent().putExtra("code", code));
                finish();
              });
          } catch (ReaderException | RuntimeException ignored) {
          } finally {
            reading.set(false);
          }
        });
      });
    } catch (Exception e) {
      toast();
      finish();
    }
  }
  private void toast() {
    Toast.makeText(this, zh ? "未能開啟相機。" : "Camera unavailable.", Toast.LENGTH_LONG).show();
  }
  private void fit(Camera.Size size, int degrees) {
    float aspect =
        degrees % 180 == 0 ? (float) size.width / size.height : (float) size.height / size.width;
    float view = (float) preview.getWidth() / preview.getHeight();
    Matrix matrix = new Matrix();
    matrix.setScale(Math.max(1, aspect / view), Math.max(1, view / aspect), preview.getWidth() / 2f,
        preview.getHeight() / 2f);
    preview.setTransform(matrix);
  }
  public void onSurfaceTextureAvailable(SurfaceTexture s, int w, int h) {
    start();
  }
  public void onSurfaceTextureSizeChanged(SurfaceTexture s, int w, int h) {}
  public boolean onSurfaceTextureDestroyed(SurfaceTexture s) {
    stop();
    return true;
  }
  public void onSurfaceTextureUpdated(SurfaceTexture s) {}
  private class Finder extends View {
    Finder(Context c) {
      super(c);
    }
    @Override
    protected void onDraw(Canvas canvas) {
      int w = getWidth(), h = getHeight();
      float r = Math.min(w, h) * .345f;
      RectF frame = new RectF(w / 2f - r, h / 2f - r, w / 2f + r, h / 2f + r);
      Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
      p.setColor(0xb5000000);
      Path mask = new Path();
      mask.setFillType(Path.FillType.EVEN_ODD);
      mask.addRect(0, 0, w, h, Path.Direction.CW);
      mask.addRoundRect(frame, dp(18), dp(18), Path.Direction.CW);
      canvas.drawPath(mask, p);
      p.setStyle(Paint.Style.STROKE);
      p.setStrokeWidth(dp(2));
      p.setColor(0xff9fe6c7);
      canvas.drawRoundRect(frame, dp(18), dp(18), p);
    }
  }
}
