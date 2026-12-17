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
    private java.io.File exportFile;
    private java.io.FileOutputStream exportStream;
    private String exportName;
    @JavascriptInterface public synchronized void beginPatchExport(String name) {
        if (exportStream != null) throw new IllegalStateException("An export is already running");
        if (name == null || name.length() > 200 || !name.endsWith(".zip") || name.contains("/") || name.contains("\\") || name.indexOf(0)>=0) throw new IllegalArgumentException("Invalid ZIP filename");
        try { exportName=name;exportFile=java.io.File.createTempFile("pd-folder-", ".zip", activity.getCacheDir());exportStream=new java.io.FileOutputStream(exportFile); }
        catch(java.io.IOException error){cancelPatchExport();throw new IllegalStateException(error);}
    }
    @JavascriptInterface public synchronized void appendPatchExport(String chunk) {
        if(exportStream==null || chunk.length()>65536) throw new IllegalStateException("Invalid ZIP chunk");
        try {exportStream.write(android.util.Base64.decode(chunk,android.util.Base64.DEFAULT));}
        catch(java.io.IOException error){cancelPatchExport();throw new IllegalStateException(error);}
    }
    @JavascriptInterface public synchronized void cancelPatchExport() {
        try{if(exportStream!=null)exportStream.close();}catch(java.io.IOException ignored){}
        exportStream=null;if(exportFile!=null)exportFile.delete();exportFile=null;
    }
    @JavascriptInterface public synchronized String finishPatchExport() {
        if(exportStream==null)throw new IllegalStateException("No ZIP export is running");
        android.net.Uri destination=null;
        try {
            exportStream.close();exportStream=null;
            if(Build.VERSION.SDK_INT>=29){
                android.content.ContentValues values=new android.content.ContentValues();
                values.put(android.provider.MediaStore.MediaColumns.DISPLAY_NAME,exportName);
                values.put(android.provider.MediaStore.MediaColumns.MIME_TYPE,"application/zip");
                values.put(android.provider.MediaStore.MediaColumns.RELATIVE_PATH,android.os.Environment.DIRECTORY_DOWNLOADS);
                values.put(android.provider.MediaStore.MediaColumns.IS_PENDING,1);
                destination=activity.getContentResolver().insert(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI,values);
                if(destination==null)throw new java.io.IOException("Downloads is unavailable");
                try(java.io.OutputStream out=activity.getContentResolver().openOutputStream(destination);java.io.InputStream in=new java.io.FileInputStream(exportFile)){
                    if(out==null)throw new java.io.IOException("Cannot write ZIP download");byte[] buffer=new byte[32768];int n;while((n=in.read(buffer))!=-1)out.write(buffer,0,n);
                }
                values.clear();values.put(android.provider.MediaStore.MediaColumns.IS_PENDING,0);activity.getContentResolver().update(destination,values,null,null);
                String savedName=exportName;try(android.database.Cursor cursor=activity.getContentResolver().query(destination,new String[]{android.provider.MediaStore.MediaColumns.DISPLAY_NAME},null,null,null)){if(cursor!=null&&cursor.moveToFirst())savedName=cursor.getString(0);}
                org.json.JSONObject result=new org.json.JSONObject();result.put("name",savedName);result.put("uri",destination.toString());result.put("download",true);cancelPatchExport();return result.toString();
            }
            // Android 8/9 use the system document picker; no storage permission is needed.
            java.io.File file=exportFile;String name=exportName;exportFile=null;
            activity.runOnUiThread(()->{ExportPicker picker=new ExportPicker();picker.file=file;picker.name=name;activity.getFragmentManager().beginTransaction().add(picker,"pd-folder-export").commit();});
            return new org.json.JSONObject().put("name",name).put("pending",true).toString();
        } catch(Exception error){if(destination!=null)activity.getContentResolver().delete(destination,null,null);cancelPatchExport();throw new IllegalStateException(error);}
    }
    public static class ExportPicker extends android.app.Fragment {
        java.io.File file;String name;
        @Override public void onCreate(android.os.Bundle state){super.onCreate(state);setRetainInstance(true);android.content.Intent intent=new android.content.Intent(android.content.Intent.ACTION_CREATE_DOCUMENT).addCategory(android.content.Intent.CATEGORY_OPENABLE).setType("application/zip").putExtra(android.content.Intent.EXTRA_TITLE,name);startActivityForResult(intent,1);}
        @Override public void onActivityResult(int request,int result,android.content.Intent data){super.onActivityResult(request,result,data);
            try{if(result==Activity.RESULT_OK&&data!=null&&file!=null){try(java.io.InputStream in=new java.io.FileInputStream(file);java.io.OutputStream out=getActivity().getContentResolver().openOutputStream(data.getData())){if(out==null)throw new java.io.IOException("Cannot save ZIP");byte[] buffer=new byte[32768];int n;while((n=in.read(buffer))!=-1)out.write(buffer,0,n);}android.widget.Toast.makeText(getActivity(),"Saved "+name,android.widget.Toast.LENGTH_LONG).show();}}
            catch(Exception error){android.widget.Toast.makeText(getActivity(),"ZIP export failed: "+error.getMessage(),android.widget.Toast.LENGTH_LONG).show();}
            finally{if(file!=null)file.delete();getFragmentManager().beginTransaction().remove(this).commitAllowingStateLoss();}
        }
    }
    private android.webkit.WebView findBrowser(View view){if(view instanceof android.webkit.WebView)return (android.webkit.WebView)view;if(view instanceof android.view.ViewGroup){android.view.ViewGroup group=(android.view.ViewGroup)view;for(int i=0;i<group.getChildCount();i++){android.webkit.WebView found=findBrowser(group.getChildAt(i));if(found!=null)return found;}}return null;}
    private void importMessage(org.json.JSONObject message){
        // One outstanding chunk bounds Java/UI queue memory for large arrangements.
        java.util.concurrent.CountDownLatch delivered=new java.util.concurrent.CountDownLatch(1);
        activity.runOnUiThread(()->{android.webkit.WebView web=findBrowser(root);if(web!=null)web.evaluateJavascript("globalThis.__gpuiPdArrangementReceive?.("+message.toString()+")",ignored->delivered.countDown());else delivered.countDown();});
        if(android.os.Looper.myLooper()!=android.os.Looper.getMainLooper())try{if(!delivered.await(30,java.util.concurrent.TimeUnit.SECONDS))throw new IllegalStateException("Arrangement import stopped responding");}catch(InterruptedException error){Thread.currentThread().interrupt();throw new IllegalStateException(error);}
    }
    @JavascriptInterface public void openArrangement(){activity.runOnUiThread(()->{ImportPicker picker=new ImportPicker();picker.owner=this;activity.getFragmentManager().beginTransaction().add(picker,"pd-arrangement-open").commit();});}
    public static class ImportPicker extends android.app.Fragment{
        PdDeviceWindow owner;
        @Override public void onCreate(android.os.Bundle state){super.onCreate(state);setRetainInstance(true);startActivityForResult(new android.content.Intent(android.content.Intent.ACTION_OPEN_DOCUMENT).addCategory(android.content.Intent.CATEGORY_OPENABLE).setType("application/zip"),1);}
        @Override public void onActivityResult(int request,int result,android.content.Intent data){super.onActivityResult(request,result,data);PdDeviceWindow target=owner;
            if(target==null){getFragmentManager().beginTransaction().remove(this).commitAllowingStateLoss();return;}
            if(result!=Activity.RESULT_OK||data==null){try{target.importMessage(new org.json.JSONObject().put("cancelled",true));}catch(Exception ignored){}}
            else{android.net.Uri uri=data.getData();new Thread(()->{try(java.io.InputStream input=target.activity.getContentResolver().openInputStream(uri)){if(input==null)throw new java.io.IOException("Cannot read arrangement");byte[] buffer=new byte[32768];long total=0;int n;while((n=input.read(buffer))!=-1){total+=n;if(total>512L*1024*1024)throw new java.io.IOException("Arrangement exceeds 512 MiB");target.importMessage(new org.json.JSONObject().put("part",android.util.Base64.encodeToString(buffer,0,n,android.util.Base64.NO_WRAP)));}target.importMessage(new org.json.JSONObject().put("done",true));}catch(Exception error){try{target.importMessage(new org.json.JSONObject().put("error",error.getMessage()));}catch(Exception ignored){}}},"pd-arrangement-reader").start();}
            getFragmentManager().beginTransaction().remove(this).commitAllowingStateLoss();
        }
    }
    @JavascriptInterface public String state() {
        return "{\"enabled\":" + enabled + ",\"backend\":\"android\"}";
    }
}
