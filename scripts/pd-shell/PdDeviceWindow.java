package org.gpuipd.patchapp;

import android.app.Activity;
import android.os.Build;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.webkit.JavascriptInterface;

/** Host-only system-bar control, exposed to the local editor page. */
public final class PdDeviceWindow {
    private final Activity activity;
    private final View root;
    private volatile boolean enabled;
    public PdDeviceWindow(Activity activity, View root) { this.activity = activity; this.root = root; }
    public boolean isFullscreen() { return enabled; }
    @JavascriptInterface public void setFullscreen(boolean value) {
        activity.runOnUiThread(() -> {
            enabled = value;
            int flags = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
            if (value) flags |= View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE;
            activity.getWindow().getDecorView().setSystemUiVisibility(flags);
            if (Build.VERSION.SDK_INT >= 30) {
                WindowInsetsController controller = activity.getWindow().getInsetsController();
                if (controller != null) {
                    controller.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                    if (value) controller.hide(WindowInsets.Type.systemBars());
                    else controller.show(WindowInsets.Type.systemBars());
                }
            }
            if (value) root.setPadding(0, 0, 0, 0);
            root.requestApplyInsets();
        });
    }
    @JavascriptInterface public String state() {
        return "{\"enabled\":" + enabled + ",\"backend\":\"android\"}";
    }
}
