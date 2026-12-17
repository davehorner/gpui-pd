package org.gpuipd.patchapp;

import android.app.Activity;
import android.media.AudioAttributes;
import android.media.MediaPlayer;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.speech.tts.Voice;
import android.webkit.JavascriptInterface;
import org.json.JSONObject;
import java.io.File;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.Locale;
import java.util.UUID;

/** Trusted application-owned WebView bridge. Each document owns synthesis and PCM playback. */
public final class PdDeviceSpeech implements AutoCloseable {
 private final Activity activity;
 private final HashMap<String,Channel> channels=new HashMap<>();
 private boolean closed;
 private final class Channel {
  TextToSpeech engine; MediaPlayer player; File playingFile; boolean ready,speaking,playing;
  String current="",job="",pending,error,voice; String voiceList="[]"; int profile;
  final HashMap<String,File> files=new HashMap<>();
  void initialize(){
   if(engine!=null||closed)return;
   engine=new TextToSpeech(activity,status->{synchronized(PdDeviceSpeech.this){
    ready=status==TextToSpeech.SUCCESS;if(!ready){error="Android speech initialization failed";speaking=false;return;}
    if(closed){engine.shutdown();return;}
    engine.setOnUtteranceProgressListener(new UtteranceProgressListener(){
     @Override public void onStart(String id){}
     @Override public void onDone(String id){activity.runOnUiThread(()->finished(id,null));}
     @Override public void onError(String id){activity.runOnUiThread(()->finished(id,"Android speech synthesis failed"));}
     @Override public void onError(String id,int code){activity.runOnUiThread(()->finished(id,"Android speech error "+code));}
    });
    org.json.JSONArray list=new org.json.JSONArray();if(engine.getVoices()!=null)for(Voice v:engine.getVoices())if(!v.isNetworkConnectionRequired()){JSONObject row=new JSONObject();try{row.put("id",v.getName());row.put("name",v.getName());row.put("language",v.getLocale().toLanguageTag());list.put(row);}catch(Exception ignored){}}voiceList=list.toString();
    startPending();
   }});
  }
  void stopPlayback(){if(player!=null){player.release();player=null;}if(playingFile!=null){playingFile.delete();playingFile=null;}speaking=false;playing=false;pending=null;job="";}
  void startPending(){
   if(!ready||pending==null||closed)return;
   ArrayList<Voice> voices=new ArrayList<>();if(engine.getVoices()!=null)for(Voice v:engine.getVoices())if(!v.isNetworkConnectionRequired()&&v.getLocale().getLanguage().equals("en"))voices.add(v);
   voices.sort(Comparator.comparing(Voice::getName));if(!voices.isEmpty())engine.setVoice(voices.get(profile%voices.size()));
   voice=engine.getVoice()==null?null:engine.getVoice().getName();
   engine.setPitch(new float[]{1f,.85f,1.15f,.95f,1.08f,.8f,1.2f,1.03f}[profile%8]);
   String text=pending;pending=null;String id=job;File file=new File(activity.getCacheDir(),"pd-speech-"+UUID.randomUUID()+".wav");files.put(id,file);
   if(engine.synthesizeToFile(text,null,file,id)==TextToSpeech.ERROR)finished(id,"Android speech synthesis could not start");
  }
  void finished(String id,String failure){synchronized(PdDeviceSpeech.this){
   File file=files.remove(id);if(closed||!job.equals(id)){if(file!=null)file.delete();return;}
   if(failure!=null||file==null){error=failure==null?"Speech audio is missing":failure;speaking=false;if(file!=null)file.delete();return;}
   try{MediaPlayer audio=new MediaPlayer();player=audio;playingFile=file;
    audio.setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build());audio.setDataSource(file.getAbsolutePath());
    audio.setOnPreparedListener(p->{synchronized(PdDeviceSpeech.this){if(closed||!job.equals(id)||player!=p){p.release();return;}p.start();playing=true;}});
    audio.setOnCompletionListener(p->{synchronized(PdDeviceSpeech.this){if(player==p){player=null;playingFile=null;speaking=false;playing=false;}p.release();file.delete();}});
    audio.setOnErrorListener((p,what,extra)->{synchronized(PdDeviceSpeech.this){if(player==p){player=null;speaking=false;playing=false;error="Speech playback error "+what;}p.release();file.delete();}return true;});audio.prepareAsync();
   }catch(Exception e){error=e.toString();speaking=false;if(player!=null){player.release();player=null;}file.delete();}
  }}
  void dispose(){stopPlayback();if(engine!=null){engine.shutdown();engine=null;}for(File file:files.values())file.delete();files.clear();}
 }
 public PdDeviceSpeech(Activity activity){this.activity=activity;}
 @JavascriptInterface public synchronized void prepareChannel(String key,int profile){if(closed)return;Channel c=channels.computeIfAbsent(key,k->new Channel());c.profile=Math.floorMod(profile,8);activity.runOnUiThread(()->{synchronized(this){c.initialize();}});}
 @JavascriptInterface public synchronized String voicesChannel(String key){Channel c=channels.get(key);return c==null?"[]":c.voiceList;}
 @JavascriptInterface public void prepare(){activity.runOnUiThread(()->{synchronized(this){if(!closed)channels.computeIfAbsent("default",k->new Channel()).initialize();}});}
 @JavascriptInterface public synchronized void speakChannel(String key,String text,String id,int profile){
  if(closed)return;if(key.length()>128||text.length()>16384)throw new IllegalArgumentException("Invalid speech request");
  Channel c=channels.computeIfAbsent(key,k->new Channel());c.current=id;c.profile=Math.floorMod(profile,8);c.stopPlayback();c.pending=text;c.job=UUID.randomUUID().toString();c.error=null;c.speaking=true;
  activity.runOnUiThread(()->{synchronized(this){c.initialize();c.startPending();}});
 }
 @JavascriptInterface public synchronized void stopChannel(String key){Channel c=channels.get(key);if(c!=null)c.stopPlayback();}
 @JavascriptInterface public synchronized String stateChannel(String key){Channel c=channels.get(key);JSONObject value=new JSONObject();try{value.put("id",c==null?"":c.current);value.put("ready",c!=null&&c.ready);value.put("voice",c!=null&&c.voice!=null?c.voice:JSONObject.NULL);value.put("speaking",c!=null&&c.speaking);value.put("phase",c==null||!c.speaking?"idle":c.playing?"playing":"synthesizing");value.put("error",c==null||c.error==null?JSONObject.NULL:c.error);}catch(Exception e){throw new IllegalStateException(e);}return value.toString();}
 @JavascriptInterface public synchronized void closeChannel(String key){Channel c=channels.remove(key);if(c!=null)activity.runOnUiThread(()->{synchronized(this){c.dispose();}});}
 @JavascriptInterface public void speak(String text,String id){speakChannel("default",text,id,0);}
 @JavascriptInterface public String state(){return stateChannel("default");}
 @JavascriptInterface public synchronized void stop(){for(Channel c:channels.values())c.stopPlayback();}
 @Override public synchronized void close(){closed=true;for(Channel c:channels.values())c.dispose();channels.clear();}
}
