package org.gpuipd.patchapp;

import android.app.Activity;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.webkit.JavascriptInterface;
import android.util.Log;
import org.json.JSONObject;

/** Device TTS for a trusted, application-owned WebView lacking Web Speech. */
public final class PdDeviceSpeech implements AutoCloseable {
    private final Activity activity;
    private TextToSpeech engine;
    private boolean ready, speaking, closed;
    private String current = "", pending, error;
    public PdDeviceSpeech(Activity activity) { this.activity = activity; }

    @JavascriptInterface public void prepare() { activity.runOnUiThread(this::initialize); }
    private synchronized void initialize() {
        if (closed || engine != null) return;
        engine = new TextToSpeech(activity, status -> {
            synchronized (PdDeviceSpeech.this) {
                if (closed) return;
                ready = status == TextToSpeech.SUCCESS;
                if (!ready) { error = "Android device speech initialization failed"; speaking = false; return; }
                engine.setOnUtteranceProgressListener(new UtteranceProgressListener() {
                    @Override public void onStart(String id) { event(id, true, null); }
                    @Override public void onDone(String id) { event(id, false, null); }
                    @Override public void onStop(String id, boolean interrupted) { event(id, false, null); }
                    @Override public void onError(String id) { event(id, false, "Android device speech failed"); }
                    @Override public void onError(String id, int code) { event(id, false, "Android device speech error " + code); }
                });
                startPending();
            }
        });
    }
    private synchronized void event(String id, boolean active, String failure) {
        if (!current.equals(id)) return;
        speaking = active;
        if (failure != null) error = failure;
        Log.d("PdDeviceSpeech", "utterance " + id + (active ? " started" : " finished") + (failure == null ? "" : " failed"));
    }
    @JavascriptInterface public synchronized void speak(String text, String id) {
        if (closed) return;
        current = id; pending = text; error = null; speaking = true;
        activity.runOnUiThread(() -> { initialize(); synchronized (PdDeviceSpeech.this) { startPending(); } });
    }
    private synchronized void startPending() {
        if (!ready || closed || pending == null) return;
        String text = pending; pending = null;
        if (engine.speak(text, TextToSpeech.QUEUE_FLUSH, null, current) == TextToSpeech.ERROR) {
            error = "Android device speech could not start"; speaking = false;
        }
    }
    @JavascriptInterface public synchronized void stop() {
        current = ""; pending = null; speaking = false;
        activity.runOnUiThread(() -> { synchronized (PdDeviceSpeech.this) { if (engine != null) engine.stop(); } });
    }
    @JavascriptInterface public synchronized String state() {
        JSONObject value = new JSONObject();
        try { value.put("id", current); value.put("ready", ready); value.put("speaking", speaking); value.put("error", error == null ? JSONObject.NULL : error); }
        catch (org.json.JSONException impossible) { throw new IllegalStateException(impossible); }
        return value.toString();
    }
    @Override public synchronized void close() {
        closed = true; stop();
        if (engine != null) { engine.shutdown(); engine = null; }
    }
}
