// Capture the rendered editor canvas, not a source-based reconstruction.
export function screenshotOptions(argument=''){
 const options=typeof argument==='string'?(argument?JSON.parse(argument):{}):argument;
 if(!options||typeof options!=='object'||Array.isArray(options)||Object.keys(options).some(k=>!['target','max_width'].includes(k)))throw new Error('Expected screenshot target and max_width');
 const target=options.target??'canvas',maxWidth=options.max_width??1600;
 if(!['canvas','window'].includes(target))throw new Error('target must be canvas or window');
 if(!Number.isInteger(maxWidth)||maxWidth<128||maxWidth>2048)throw new Error('max_width must be 128..2048');return {target,maxWidth};
}
export function screenshotCrop(pixels,logical,view,target){
 if(logical.some(v=>!Number.isFinite(v)||v<=0))throw new Error('Window has no visible client area');
 if(target==='window')return [0,0,...pixels];
 const rect=[...view.origin,...view.viewport];if(rect.some(v=>!Number.isFinite(v))||rect[2]<=0||rect[3]<=0)throw new Error('The Pd canvas is not visible; open the patch view or hide the dock');
 const scale=[pixels[0]/logical[0],pixels[1]/logical[1]],clip=(v,i)=>Math.max(0,Math.min(pixels[i],v));
 const x=clip(Math.floor(rect[0]*scale[0]),0),y=clip(Math.floor(rect[1]*scale[1]),1),right=clip(Math.ceil((rect[0]+rect[2])*scale[0]),0),bottom=clip(Math.ceil((rect[1]+rect[3])*scale[1]),1);
 if(right<=x||bottom<=y)throw new Error('The Pd canvas is outside the rendered window');return [x,y,right-x,bottom-y];
}
export async function captureEditorScreenshot(wasm,argument=''){
 const {target,maxWidth}=screenshotOptions(argument),canvas=document.querySelector('canvas');if(!canvas)throw new Error('The editor canvas is unavailable');
 // Request fresh GPUI paint before reading the WebGPU/WebGL canvas.
 wasm.editor_command('redraw','');
 return await new Promise((resolve,reject)=>requestAnimationFrame(()=>{try{
  const view=JSON.parse(wasm.editor_command('capture-view','')),rect=canvas.getBoundingClientRect(),windowPixels=[canvas.width,canvas.height],windowLogical=[rect.width,rect.height],crop=screenshotCrop(windowPixels,windowLogical,view,target);if(target==='canvas'&&view.document_visible===false)throw new Error('The Pd document is hidden; use target window or open a patch first');
  const width=Math.min(crop[2],maxWidth),height=Math.max(1,Math.round(crop[3]*width/crop[2]));const output=document.createElement('canvas');output.width=width;output.height=height;
  const context=output.getContext('2d');if(!context)throw new Error('The screenshot encoder is unavailable');context.drawImage(canvas,...crop,0,0,width,height);const data=output.toDataURL('image/png').split(',')[1];if(!data||data.length>3400000)throw new Error('Screenshot exceeds the bridge size limit; reduce max_width');
  resolve(JSON.stringify({target,mimeType:'image/png',data,width,height,window_pixels:windowPixels,window_logical:windowLogical,crop_pixels:crop,view,content:'Rendered editor viewport; excludes browser chrome and other applications'}));
 }catch(error){reject(error);}}));
}
