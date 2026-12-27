package app.sable.companion;

import android.content.Context;
import android.graphics.*;
import android.graphics.drawable.*;

/** Static highlights and soft light. No live blur, bitmap cache or frame timer. */
final class Glass {
  private Glass() {}
  private static int mix(int color, int target, float amount, int alpha) {
    return Color.argb(alpha,
        Math.round(Color.red(color) * (1 - amount) + Color.red(target) * amount),
        Math.round(Color.green(color) * (1 - amount) + Color.green(target) * amount),
        Math.round(Color.blue(color) * (1 - amount) + Color.blue(target) * amount));
  }
  static GradientDrawable surface(Context ctx, int color, int radius) {
    float density = ctx.getResources().getDisplayMetrics().density;
    GradientDrawable pane = new GradientDrawable();
    pane.setCornerRadius(radius * density);
    if (color == 0 || color == -1) {
      pane.setColor(color);
      return pane;
    }
    boolean accent = Color.green(color) > 160;
    pane.setOrientation(GradientDrawable.Orientation.TOP_BOTTOM);
    pane.setColors(new int[] {mix(color, 0xffd2f2ff, accent ? .35f : .095f, 230),
        mix(color, 0xff85c7cd, .04f, 207), mix(color, 0xff091127, accent ? .065f : .16f, 222),
        mix(color, 0xff719191, .06f, 231)});
    pane.setStroke(Math.max(1, Math.round(density * .65f)), accent ? 0x92eafff7 : 0x395f9caa);
    return pane;
  }
  static Drawable sky() {
    return new Drawable() {
      private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.DITHER_FLAG);
      private Shader left, right;
      @Override
      protected void onBoundsChange(Rect b) {
        float w = b.width(), h = b.height(), size = Math.max(1, Math.min(w, h));
        left = new RadialGradient(w * .14f, h * .30f, size * .75f,
            new int[] {0x6e23625e, 0x3d225054, 0x00204d4d}, new float[] {0, .46f, 1f},
            Shader.TileMode.CLAMP);
        right = new RadialGradient(w * .91f, h * .55f, size * .79f,
            new int[] {0x70514784, 0x393c345e, 0x00413872}, new float[] {0, .54f, 1f},
            Shader.TileMode.CLAMP);
      }
      @Override
      public void draw(Canvas canvas) {
        Rect b = getBounds();
        p.setShader(null);
        p.setColor(0xff0f161e);
        canvas.drawRect(b, p);
        p.setShader(left);
        canvas.drawRect(b, p);
        p.setShader(right);
        canvas.drawRect(b, p);
        p.setShader(null);
      }
      @Override
      public void setAlpha(int alpha) {}
      @Override
      public void setColorFilter(ColorFilter colorFilter) {}
      @Override
      public int getOpacity() {
        return PixelFormat.OPAQUE;
      }
    };
  }
}
