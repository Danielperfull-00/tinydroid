package id.tinydroid.home;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.*;
import android.graphics.drawable.*;
import android.os.*;
import android.view.*;
import android.widget.*;
import java.text.SimpleDateFormat;
import java.util.*;
import tinydroid.Apps;
import tinydroid.Sys;

import static tinydroid.Sys.tr;

/** Modern dark/light home launcher with clean clock, RAM bar, and responsive app grid. */
public class Home extends Activity {
    static final int LIMIT = 50;
    final Handler h = new Handler(Looper.getMainLooper());
    final List<Apps.App> apps = new ArrayList<>();
    final Map<String, Bitmap> icons = new HashMap<>();
    int waiting, seen;
    boolean dark;
    Grid grid;
    TextView clock, date, used;
    Gauge gauge;

    int dp(float v) { return Math.round(v * getResources().getDisplayMetrics().density); }
    boolean isNight() { return (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES; }

    TextView text(float sp, int color, String font) {
        TextView t = new TextView(this);
        t.setTextSize(sp);
        t.setTextColor(color);
        t.setTypeface(Typeface.create(font, 0));
        t.setIncludeFontPadding(false);
        return t;
    }

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        dark = isNight();
        getWindow().getDecorView().setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
            | (dark ? 0 : View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR)
        );
        boolean lies = getResources().getConfiguration().orientation == Configuration.ORIENTATION_LANDSCAPE;

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(lies ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
        root.setBackground(new Backdrop(dark));

        // Header: clean clock & date
        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.VERTICAL);
        top.setGravity(lies ? Gravity.CENTER_VERTICAL : Gravity.BOTTOM);
        top.setPadding(dp(24), dp(lies ? 28 : 48), dp(24), dp(lies ? 28 : 22));

        int clockCol = dark ? 0xfff5f7fa : 0xff0f172a;
        int dateCol = dark ? 0xff9aa5bd : 0xff475569;
        clock = text(lies ? 50 : 54, clockCol, "sans-serif-light");
        clock.setSingleLine(true);
        clock.setLetterSpacing(-0.02f);
        date = text(14, dateCol, "sans-serif");
        date.setSingleLine(true);
        top.addView(clock);
        LinearLayout.LayoutParams dl = new LinearLayout.LayoutParams(-2, -2);
        dl.topMargin = dp(4);
        top.addView(date, dl);

        root.addView(top, lies ? new LinearLayout.LayoutParams(dp(240), -1) : new LinearLayout.LayoutParams(-1, dp(164)));

        // Main sheet
        LinearLayout sheet = new LinearLayout(this);
        sheet.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable g = new GradientDrawable();
        g.setColor(dark ? 0xff16181f : 0xffffffff);
        float r = dp(24);
        g.setCornerRadii(lies ? new float[] { r, r, 0, 0, 0, 0, r, r } : new float[] { r, r, r, r, 0, 0, 0, 0 });
        if (dark) g.setStroke(dp(1), 0xff232734);
        sheet.setBackground(g);
        sheet.setPadding(dp(14), dp(lies ? 26 : 18), dp(14), 0);

        // Compact RAM meter row
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(8), 0, dp(8), 0);
        used = text(18, dark ? 0xfff1f5f9 : 0xff0f172a, "sans-serif-medium");
        TextView of = text(12, dark ? 0xff8b95ab : 0xff64748b, "sans-serif");
        of.setText(tr("RAM del sistema · límite {0} MB", LIMIT));
        of.setSingleLine(true);
        of.setEllipsize(android.text.TextUtils.TruncateAt.END);
        row.addView(used);
        LinearLayout.LayoutParams ol = new LinearLayout.LayoutParams(0, -2, 1);
        ol.setMarginStart(dp(8));
        row.addView(of, ol);
        sheet.addView(row);

        gauge = new Gauge(this, dark);
        LinearLayout.LayoutParams gl = new LinearLayout.LayoutParams(-1, dp(6));
        gl.setMargins(dp(8), dp(8), dp(8), dp(12));
        sheet.addView(gauge, gl);

        grid = new Grid(this);
        sheet.addView(grid, new LinearLayout.LayoutParams(-1, 0, 1));
        root.addView(sheet, lies ? new LinearLayout.LayoutParams(0, -1, 1) : new LinearLayout.LayoutParams(-1, 0, 1));
        setContentView(root);
        reload();
    }

    @Override protected void onResume() { super.onResume(); h.post(tick); h.post(meter); }
    @Override protected void onPause() { super.onPause(); h.removeCallbacks(tick); h.removeCallbacks(meter); }
    @Override public void onBackPressed() { }

    final Runnable tick = new Runnable() { public void run() {
        Date d = new Date();
        boolean h24 = android.text.format.DateFormat.is24HourFormat(Home.this);
        Locale l = getResources().getConfiguration().getLocales().get(0);
        clock.setText(new SimpleDateFormat(h24 ? "HH:mm" : "h:mm", l).format(d));
        String ds = new SimpleDateFormat(android.text.format.DateFormat.getBestDateTimePattern(l, "EEEEdMMMM"), l).format(d);
        if (!ds.isEmpty()) ds = Character.toUpperCase(ds.charAt(0)) + ds.substring(1);
        date.setText(ds);
        h.postDelayed(this, 60_000 - System.currentTimeMillis() % 60_000 + 20);
    } };

    final Runnable meter = new Runnable() { int last = -1; public void run() {
        if (seen != Apps.turn && waiting == 0) reload();
        long[] m = Sys.memory();
        int mb = Math.round((m[1] != 0 ? m[1] : m[0]) / 1024f);
        if (mb != last) { last = mb; used.setText(mb + " MB"); gauge.set(mb / (float) LIMIT); }
        h.postDelayed(this, 2000);
    } };

    static TextView more(Activity a, int side) {
        float k = a.getResources().getDisplayMetrics().density;
        TextView tv = new TextView(a);
        tv.setText(tr("What is sent, and how to turn it off")); tv.setTextSize(15); tv.setTextColor(0xff3b82f6); tv.setPaintFlags(tv.getPaintFlags() | Paint.UNDERLINE_TEXT_FLAG);
        tv.setGravity(Gravity.CENTER_VERTICAL); tv.setTextAlignment(View.TEXT_ALIGNMENT_VIEW_START); tv.setMinHeight(Math.round(48 * k)); tv.setPadding(Math.round(side * k), 0, Math.round(side * k), 0);
        tv.setOnClickListener(v -> Sys.host("url " + tinydroid.Stats.PAGE));
        return tv;
    }
    void reload() {
        apps.clear();
        seen = Apps.turn;
        for (Apps.App a : Apps.list()) if (!a.home && !a.main.isEmpty()) apps.add(a);
        for (String[] x : new String[][] { { "/files", "Files", tr("Files") }, { "/settings", "Settings", tr("Settings") } }) {
            Apps.App f = new Apps.App();
            f.file = x[0]; f.pkg = getPackageName(); f.main = "id.tinydroid.home." + x[1]; f.label = x[2]; f.version = "";
            apps.add(f);
        }
        apps.sort((x, y) -> x.label.compareToIgnoreCase(y.label));
        final List<String> w = Apps.fresh();
        waiting = w.size();
        grid.fill();
        if (w.isEmpty()) { names(); return; }
        new Thread(() -> {
            Apps.App a = Apps.add(w.get(0));
            h.post(a == null && new java.io.File(w.get(0)).exists() ? () -> {
                Toast.makeText(this, tr("This APK can't be read"), 1).show();
                waiting = 0;
                grid.fill();
            } : this::reload);
        }, "installer").start();
    }

    private static String asked;
    void names() {
        final List<String> l = new ArrayList<>();
        for (Apps.App a : apps) if (!own(a) && !a.named) l.add(a.file);
        if (l.isEmpty() || Apps.tongues().equals(asked)) return;
        asked = Apps.tongues();
        new Thread(() -> { for (String f : l) Apps.add(f); h.post(this::reload); }, "names").start();
    }

    void open(Apps.App a) {
        startActivity(new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setClassName(a.pkg, a.main)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED));
    }

    static boolean own(Apps.App a) { return a.file.equals("/files") || a.file.equals("/settings"); }

    void menu(Apps.App a) {
        if (own(a)) { open(a); return; }
        final List<String> l = new ArrayList<>();
        l.add(tr("Open"));
        l.add(tr("Clear data"));
        if (!a.system) l.add(tr("Uninstall"));
        new android.app.AlertDialog.Builder(this).setTitle(a.label + " " + a.version).setItems(l.toArray(new String[0]), (d, i) -> {
            if (i == 0) open(a);
            else if (i == 1) { Apps.clear(a); Toast.makeText(this, tr("Cleared the data of {0}", a.label), 0).show(); }
            else { Apps.remove(a); reload(); }
        }).show();
    }

    class Grid extends ScrollView {
        final Board board;
        Grid(Context c) { super(c); setVerticalScrollBarEnabled(false); board = new Board(c); addView(board); }
        void fill() { board.requestLayout(); board.invalidate(); }
    }

    class Board extends View {
        final Paint p = new Paint(1), t = new Paint(1), s = new Paint(1);
        final RectF dst = new RectF();
        final int i56 = dp(54), H = dp(102);
        int down = -1, cols = 4;
        final Runnable hold = () -> { if (down >= 0 && down < apps.size()) { Apps.App a = apps.get(down); down = -1; invalidate(); menu(a); } };

        Board(Context c) {
            super(c);
            t.setTextSize(dp(12.5f)); t.setTextAlign(Paint.Align.CENTER);
            t.setColor(dark ? 0xffe2e8f0 : 0xff1e293b);
            s.setTextSize(dp(10.5f)); s.setTextAlign(Paint.Align.CENTER);
            s.setColor(dark ? 0xff7c879e : 0xff64748b);
        }

        int count() { return apps.size() + waiting + 1; }
        int calcCols(int width) { return Math.max(2, Math.min(7, width / dp(88))); }
        boolean back() { return getLayoutDirection() == LAYOUT_DIRECTION_RTL; }

        @Override protected void onMeasure(int w, int h) {
            int W = MeasureSpec.getSize(w);
            cols = calcCols(W);
            int rows = (count() + cols - 1) / cols;
            setMeasuredDimension(W, rows * H + dp(18));
        }

        @Override protected void onDraw(Canvas c) {
            cols = calcCols(getWidth());
            float w = getWidth() / (float) cols;
            int n = count();
            for (int i = 0; i < n; i++) {
                int col = i % cols, row = i / cols;
                float cx = (back() ? cols - 1 - col : col) * w + w / 2f;
                float top = row * H + dp(12);
                if (i == down) {
                    p.setColor(dark ? 0x223b82f6 : 0x162563eb);
                    c.drawRoundRect(cx - w / 2f + dp(4), top - dp(6), cx + w / 2f - dp(4), top + H - dp(10), dp(14), dp(14), p);
                }
                float sz = Math.min(i56, w * 0.62f);
                dst.set(cx - sz / 2f, top, cx + sz / 2f, top + sz);
                String label, sub = "";
                if (i < apps.size()) {
                    Apps.App a = apps.get(i);
                    label = a.label;
                    int rm = a.ram(); if (rm > 0) sub = Math.round(rm / 1024f) + " MB";
                    if (a.file.equals("/files")) files(c);
                    else if (a.file.equals("/settings")) knobs(c);
                    else {
                        Bitmap bm = icons.get(a.pkg);
                        if (bm == null && !icons.containsKey(a.pkg)) { bm = a.icon(); if (bm != null) icons.put(a.pkg, bm); }
                        if (bm != null) c.drawBitmap(bm, null, dst, p);
                        else { p.setColor(dark ? 0xff252b3a : 0xffe2e8f0); c.drawRoundRect(dst, dp(15), dp(15), p); }
                    }
                } else {
                    boolean add = i == n - 1;
                    label = add ? tr("Open APK") : tr("Installing");
                    p.setColor(dark ? 0xff1e2433 : 0xffeef2ff);
                    c.drawRoundRect(dst, dp(15), dp(15), p);
                    p.setColor(dark ? 0xff60a5fa : 0xff2563eb);
                    float q = dp(2.2f) / 2f, k = sz * 0.19f, cy = top + sz / 2f;
                    if (add) {
                        c.drawRoundRect(cx - k, cy - q, cx + k, cy + q, q, q, p);
                        c.drawRoundRect(cx - q, cy - k, cx + q, cy + k, q, q, p);
                    } else {
                        for (int j = -1; j <= 1; j++) c.drawCircle(cx + j * dp(9), cy, dp(2.8f), p);
                    }
                }
                c.drawText(fit(label, w - dp(6)), cx, top + sz + dp(17), t);
                if (!sub.isEmpty()) c.drawText(sub, cx, top + sz + dp(31), s);
            }
        }

        void files(Canvas c) {
            float x = dst.left, y = dst.top, z = dst.width();
            p.setColor(dark ? 0xff1f293d : 0xff1e3a8a); c.drawRoundRect(dst, dp(15), dp(15), p);
            p.setColor(dark ? 0xff60a5fa : 0xff60a5fa); c.drawRoundRect(x + z * .22f, y + z * .28f, x + z * .50f, y + z * .48f, z * .05f, z * .05f, p);
            p.setColor(dark ? 0xffe2e8f0 : 0xffeff6ff); c.drawRoundRect(x + z * .22f, y + z * .36f, x + z * .78f, y + z * .72f, z * .06f, z * .06f, p);
        }

        void knobs(Canvas c) {
            float x = dst.left, y = dst.top, z = dst.width(), hh = z * .034f;
            p.setColor(dark ? 0xff1f293d : 0xff1e3a8a); c.drawRoundRect(dst, dp(15), dp(15), p);
            float[] at = { .62f, .38f, .56f };
            for (int i = 0; i < 3; i++) {
                float v = y + z * (.31f + .19f * i), k = x + z * at[i];
                p.setColor(dark ? 0xff60a5fa : 0xff60a5fa); c.drawRoundRect(x + z * .22f, v - hh, x + z * .78f, v + hh, hh, hh, p);
                p.setColor(dark ? 0xffe2e8f0 : 0xffeff6ff); c.drawCircle(k, v, z * .072f, p);
            }
        }

        String fit(String n, float w) {
            if (t.measureText(n) <= w) return n;
            int k = t.breakText(n, true, w - t.measureText("…"), null);
            return n.substring(0, Math.max(0, k)).trim() + "…";
        }

        @Override public boolean onTouchEvent(MotionEvent e) {
            int col = Math.min(cols - 1, Math.max(0, (int) ((back() ? getWidth() - 1 - e.getX() : e.getX()) * cols / getWidth())));
            int i = (int) (e.getY() / H) * cols + col;
            switch (e.getAction()) {
                case MotionEvent.ACTION_DOWN: down = i < count() ? i : -1; h.postDelayed(hold, ViewConfiguration.getLongPressTimeout()); invalidate(); return true;
                case MotionEvent.ACTION_UP: h.removeCallbacks(hold); if (down == i && i >= 0) { if (i < apps.size()) open(apps.get(i)); else if (i == count() - 1) Sys.host("pick"); } down = -1; invalidate(); return true;
                case MotionEvent.ACTION_CANCEL: h.removeCallbacks(hold); down = -1; invalidate(); return true;
            }
            return true;
        }
    }

    static class Gauge extends View {
        final Paint p = new Paint(1);
        final boolean dark;
        float v;
        Gauge(Context c, boolean dark) { super(c); this.dark = dark; }
        void set(float x) { v = Math.min(1, x); invalidate(); }
        @Override protected void onDraw(Canvas c) {
            float w = getWidth(), hh = getHeight(), r = hh / 2f;
            p.setColor(dark ? 0xff252a38 : 0xffe2e8f0);
            c.drawRoundRect(0, 0, w, hh, r, r, p);
            p.setColor(dark ? 0xff3b82f6 : 0xff2563eb);
            c.drawRoundRect(0, 0, Math.max(hh, w * v), hh, r, r, p);
        }
    }

    /** Sleek minimal gradient backdrop with soft radial glow (no cartoon clouds). */
    static class Backdrop extends Drawable {
        final boolean dark;
        final Paint p = new Paint(1);
        Backdrop(boolean dark) { this.dark = dark; }
        @Override public void draw(Canvas c) {
            Rect b = getBounds();
            int w = Math.max(1, b.width()), h = Math.max(1, b.height());
            p.setShader(new LinearGradient(0, 0, w, h, dark ? 0xff0d1017 : 0xffeef2ff, dark ? 0xff161c2a : 0xffdce6fa, Shader.TileMode.CLAMP));
            c.drawRect(b, p);
            p.setShader(new RadialGradient(w * 0.85f, h * 0.08f, Math.max(w, h) * 0.55f, dark ? 0x402b58b8 : 0x4093c5fd, 0x00000000, Shader.TileMode.CLAMP));
            c.drawRect(b, p);
            p.setShader(null);
        }
        @Override public void setAlpha(int a) { }
        @Override public void setColorFilter(ColorFilter f) { }
        @Override public int getOpacity() { return PixelFormat.OPAQUE; }
    }
}
