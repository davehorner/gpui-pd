/* MIT. GStreamer-backed soundfiler interface for the embedded player abstraction.
 * Decoding belongs to the host callback; Pd array access stays on the Pd thread. */
#include "m_pd.h"
#include "g_canvas.h"
#include "d_soundfile.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <limits.h>
#ifdef _WIN32
#include <io.h>
#define close _close
#else
#include <unistd.h>
#endif
typedef int (*t_decode)(const char*,float**,size_t*,int*,int*,char*,size_t);
typedef void (*t_release)(float*,size_t);
extern int gpui_media_decode_pd(const char*,float**,size_t*,int*,int*,char*,size_t);
extern void gpui_media_release_pd(float*,size_t);
static t_decode decode=gpui_media_decode_pd;
static t_release release=gpui_media_release_pd;
void gpui_media_decoder(t_decode d,t_release r){decode=d;release=r;}

/* Called on Pd's soundfile worker only after native header detection fails.
   A private temporary PCM descriptor preserves readsf~'s FIFO/transport logic. */
int gpui_media_open_soundfile(const char *directory,const char *name,t_soundfile *sf,size_t skip){
    if(!decode||!release||decode==gpui_media_decode_pd)return -1;
    char path[MAXPDSTRING*2],error[1024]={0};float *pcm=0;size_t samples=0;int channels=0,rate=0;
    snprintf(path,sizeof(path),"%s/%s",directory,name);
    if(!decode(path,&pcm,&samples,&channels,&rate,error,sizeof(error)))return -1;
    if(!pcm||channels<1||channels>64||rate<1||samples%channels){if(pcm)release(pcm,samples);return -1;}
    size_t frames=samples/channels;if(skip>frames)skip=frames;
    size_t remaining=(frames-skip)*channels;
    FILE *file=tmpfile();if(!file){release(pcm,samples);return -1;}
    int ok=fwrite(pcm+skip*channels,sizeof(float),remaining,file)==remaining;
    release(pcm,samples);
    if(!ok||fflush(file)||fseek(file,0,SEEK_SET)){fclose(file);return -1;}
#ifdef _WIN32
    int fd=_dup(_fileno(file));
#else
    int fd=dup(fileno(file));
#endif
    fclose(file);if(fd<0)return -1;
    union {unsigned int word;unsigned char bytes[4];} endian={1};
    sf->sf_fd=fd;sf->sf_type=0;sf->sf_samplerate=rate;sf->sf_nchannels=channels;
    sf->sf_bytespersample=4;sf->sf_bytesperframe=channels*4;sf->sf_headersize=0;
    sf->sf_bigendian=endian.bytes[0]==0;sf->sf_bytelimit=remaining*sizeof(float);
    return fd;
}
typedef struct {t_object object;t_canvas *canvas;t_outlet *info;} t_gst_file;
static t_class *file_class;
typedef struct {t_object object;t_canvas *canvas;t_symbol *array;size_t frames;int channels,rate;} t_media_info;
static t_class *sfload_class,*sfinfo_class;
static int media_read(t_media_info*x,t_symbol*file,float **pcm,size_t*samples,int*channels,int*rate){
    if(!decode||!release){pd_error(x,"GStreamer decoder is not configured");return 0;}
    char directory[MAXPDSTRING],*name,path[MAXPDSTRING*2],error[1024]={0};
    int fd=canvas_open(x->canvas,file->s_name,"",directory,&name,MAXPDSTRING,1);
    if(fd<0){pd_error(x,"Audio file not found: %s",file->s_name);return 0;}close(fd);
    snprintf(path,sizeof(path),"%s/%s",directory,name);
    if(!decode(path,pcm,samples,channels,rate,error,sizeof(error))){pd_error(x,"Audio decoder: %s",error);return 0;}
    if(!*pcm||*channels<1||*channels>64||*rate<1||*samples%*channels){if(*pcm)release(*pcm,*samples);pd_error(x,"GStreamer: invalid PCM");return 0;}
    x->frames=*samples/ *channels;x->channels=*channels;x->rate=*rate;return 1;
}
static void info_read(t_media_info*x,t_symbol*file){float*pcm=0;size_t n;int channels,rate;if(media_read(x,file,&pcm,&n,&channels,&rate))release(pcm,n);}
static void info_value(t_media_info*x,t_symbol*s,int argc,t_atom*argv){
    (void)argc;(void)argv;t_atom a;
    if(s==gensym("channels"))SETFLOAT(&a,x->channels);
    else if(s==gensym("sr")||s==gensym("samplerate"))SETFLOAT(&a,x->rate);
    else if(s==gensym("size"))SETFLOAT(&a,x->frames);
    else if(s==gensym("bits"))SETFLOAT(&a,32);
    else{pd_error(x,"sfinfo: unsupported query %s",s->s_name);return;}
    outlet_anything(x->object.ob_outlet,s,1,&a);
}
static void sfload_set(t_media_info*x,t_symbol*array){x->array=array;}
static void sfload_threaded(t_media_info*x,t_floatarg f){if(f!=0)pd_error(x,"sfload: this GStreamer host supports synchronous loading only");}
static void sfload_load(t_media_info*x,t_symbol*s,int argc,t_atom*argv){
    (void)s;if(!argc||argv->a_type!=A_SYMBOL||x->array==&s_){pd_error(x,"sfload: load requires filename and a configured array name");return;}
    float *pcm=0;size_t samples=0;int channels=0,rate=0;
    if(!media_read(x,atom_getsymbol(argv),&pcm,&samples,&channels,&rate))return;
    int selected=argc>1?(int)atom_getfloat(argv+1):-1;
    double ms=argc>2?atom_getfloat(argv+2):-1,onset=argc>3?atom_getfloat(argv+3):0;
    if(selected < -1||selected>=channels||onset<0){release(pcm,samples);pd_error(x,"sfload: invalid channel or onset");return;}
    size_t skip=(size_t)(onset*rate/1000.);if(skip>x->frames)skip=x->frames;
    size_t frames=x->frames-skip;
    if(ms>0){if(ms*rate/1000.>32*1024*1024){release(pcm,samples);pd_error(x,"sfload: array size exceeds limit");return;}frames=(size_t)(ms*rate/1000.);}
    int loaded=0;
    for(int c=0;c<channels;c++){
        if(selected>=0&&c!=selected)continue;
        char name[MAXPDSTRING];snprintf(name,sizeof(name),"%d-%s",c,x->array->s_name);
        t_garray*array=(t_garray*)pd_findbyclass(gensym(name),garray_class);
        if(!array&&(selected>=0||channels==1))array=(t_garray*)pd_findbyclass(x->array,garray_class);
        if(!array)continue;
        if(ms!=0)garray_resize_long(array,(long)frames);
        int size;t_word*data;if(!garray_getfloatwords(array,&size,&data))continue;
        for(int i=0;i<size;i++)data[i].w_float=(size_t)i<frames&&skip+i<x->frames?pcm[(skip+i)*channels+c]:0;
        garray_redraw(array);loaded++;
    }
    release(pcm,samples);
    if(!loaded){pd_error(x,"sfload: no matching arrays for %s",x->array->s_name);return;}
    t_atom a[4];SETFLOAT(a,x->frames);SETFLOAT(a+1,rate);SETFLOAT(a+2,channels);SETFLOAT(a+3,32);outlet_list(x->object.ob_outlet,&s_list,4,a);
}
static void *info_new(void){t_media_info*x=(t_media_info*)pd_new(sfinfo_class);x->canvas=canvas_getcurrent();outlet_new(&x->object,&s_anything);return x;}
static void *sfload_new(t_symbol*s,int argc,t_atom*argv){
    (void)s;t_media_info*x=(t_media_info*)pd_new(sfload_class);x->canvas=canvas_getcurrent();x->array=&s_;
    for(int i=0;i<argc;i++){t_symbol*arg=atom_getsymbol(argv+i);if(arg!=gensym("-t"))x->array=arg;}
    outlet_new(&x->object,&s_list);return x;
}
static void file_read(t_gst_file*x,t_symbol*s,int count,t_atom*args){
    (void)s;int resize=0;size_t skip=0,limit=LONG_MAX;
    while(count&&args->a_type==A_SYMBOL&&atom_getsymbol(args)->s_name[0]=='-'){
        const char *flag=atom_getsymbol(args)->s_name;
        if(!strcmp(flag,"-resize")){resize=1;args++;count--;}
        else if((!strcmp(flag,"-maxsize")||!strcmp(flag,"-skip"))&&count>=2){
            double value=atom_getfloat(args+1);if(!(value>=0&&value<=LONG_MAX)){pd_error(x,"GStreamer: invalid read limit");return;}
            if(!strcmp(flag,"-skip"))skip=(size_t)value;else limit=(size_t)value;args+=2;count-=2;
        }else{pd_error(x,"GStreamer: unsupported soundfiler option %s",flag);return;}
    }
    if(!count||args->a_type!=A_SYMBOL||count>65){pd_error(x,"GStreamer: read requires filename and at most 64 arrays");return;}
    if(!decode||!release){pd_error(x,"GStreamer decoder is not configured by this host");return;}
    char directory[MAXPDSTRING],*name,path[MAXPDSTRING*2],error[1024]={0};
    const char *filename=atom_getsymbol(args)->s_name;
    int fd=canvas_open(x->canvas,filename,"",directory,&name,MAXPDSTRING,1);
    if(fd<0){pd_error(x,"Audio file not found: %s",filename);return;}close(fd);
    snprintf(path,sizeof(path),"%s/%s",directory,name);
    float *pcm=0;size_t samples=0;int channels=0,rate=0;
    if(!decode(path,&pcm,&samples,&channels,&rate,error,sizeof(error))){pd_error(x,"Audio decoder: %s",error);return;}
    if(!pcm||channels<1||channels>64||rate<1||samples%(size_t)channels){if(pcm)release(pcm,samples);pd_error(x,"GStreamer: invalid decoded audio");return;}
    size_t frames=samples/channels;if(skip>frames)skip=frames;frames-=skip;if(frames>limit)frames=limit;
    t_garray *arrays[64];int targets=count-1;
    for(int c=0;c<targets;c++){
        arrays[c]=(t_garray*)pd_findbyclass(atom_getsymbol(args+c+1),garray_class);
        if(!arrays[c]){pd_error(x,"GStreamer: no such array %s",atom_getsymbol(args+c+1)->s_name);release(pcm,samples);return;}
    }
    for(int c=0;c<targets;c++){
        if(resize)garray_resize_long(arrays[c],(long)frames);
        int size;t_word *data;
        if(!garray_getfloatwords(arrays[c],&size,&data)){pd_error(x,"GStreamer: array has no float storage");release(pcm,samples);return;}
        for(int i=0;i<size;i++)data[i].w_float=(size_t)i<frames&&c<channels?pcm[(skip+i)*channels+c]:0;
        garray_redraw(arrays[c]);
    }
    release(pcm,samples);
    t_atom info[5];float values[]={rate,0,channels,4,0};for(int i=0;i<5;i++)SETFLOAT(info+i,values[i]);
    outlet_list(x->info,&s_list,5,info);outlet_float(x->object.ob_outlet,(t_float)frames);
}
static void *file_new(void){
    t_gst_file*x=(t_gst_file*)pd_new(file_class);x->canvas=canvas_getcurrent();outlet_new(&x->object,&s_float);x->info=outlet_new(&x->object,&s_list);return x;
}
void gpui_gstreamer_setup(void){
    if(file_class)return;
    file_class=class_new(gensym("gpui/gst-soundfiler"),(t_newmethod)file_new,0,sizeof(t_gst_file),CLASS_DEFAULT,0);
    class_addmethod(file_class,(t_method)file_read,gensym("read"),A_GIMME,0);
    sfload_class=class_new(gensym("else/sfload"),(t_newmethod)sfload_new,0,sizeof(t_media_info),CLASS_DEFAULT,A_GIMME,0);
    class_addcreator((t_newmethod)sfload_new,gensym("sfload"),A_GIMME,0);
    class_addmethod(sfload_class,(t_method)sfload_load,gensym("load"),A_GIMME,0);
    class_addmethod(sfload_class,(t_method)sfload_set,gensym("set"),A_SYMBOL,0);
    class_addmethod(sfload_class,(t_method)sfload_threaded,gensym("threaded"),A_FLOAT,0);
    sfinfo_class=class_new(gensym("else/sfinfo"),(t_newmethod)info_new,0,sizeof(t_media_info),CLASS_DEFAULT,0);
    class_addmethod(sfinfo_class,(t_method)info_read,gensym("read"),A_SYMBOL,0);class_addanything(sfinfo_class,info_value);
}
