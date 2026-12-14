/* Copyright (c) 2026 David Horner. MIT (see LICENSE-MIT.txt).
   Independent implementations; no SuperCollider, iemguts or zexy code. */
#include "m_pd.h"
#include "g_canvas.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>

t_rtext *glist_findrtext(t_glist *canvas,t_text *text){return glist_getrtext(canvas,text,0);}
int rtext_width(t_rtext *text){int x1=0,y1=0,x2=0,y2=0;if(text)rtext_getrect(text,&x1,&y1,&x2,&y2);return x2-x1;}
int rtext_height(t_rtext *text){int x1=0,y1=0,x2=0,y2=0;if(text)rtext_getrect(text,&x1,&y1,&x2,&y2);return y2-y1;}

int magic_isnan(t_float value){return isnan(value);}
void magic_setnan(t_float *value){*value=NAN;}
int magic_inlet_connection(t_object *object,t_glist *canvas,int inlet,t_symbol *kind){
    t_linetraverser iter;linetraverser_start(&iter,canvas);
    while(linetraverser_next(&iter))if(iter.tr_ob2==object&&iter.tr_inno==inlet&&(!kind||outlet_getsymbol(iter.tr_outlet)==kind))return 1;
    return 0;
}

typedef struct {t_object object;t_symbol *delimiter;} t_gpui_split;
static t_class *split_class;
static void split_delimiter(t_gpui_split *x,t_symbol *s){x->delimiter=s;}
static void split_symbol(t_gpui_split *x,t_symbol *symbol){
    const char *source=symbol->s_name,*delimiter=x->delimiter->s_name;
    size_t size=strlen(source),step=strlen(delimiter);if(!strcmp(delimiter,"empty"))step=0;
    if(size>65536){pd_error(x,"separate: input exceeds 64 KiB");return;}
    t_atom *atoms=getbytes((size+1)*sizeof(t_atom));int count=0;size_t pos=0;
    while(pos<size){
        const char *end=step?strstr(source+pos,delimiter):NULL;
        size_t length=step?(end?(size_t)(end-source)-pos:size-pos):1;
        if(!step){unsigned char byte=(unsigned char)source[pos];length=byte<128?1:byte<224?2:byte<240?3:4;if(pos+length>size)length=size-pos;}
        if(length){char *token=getbytes(length+1);memcpy(token,source+pos,length);token[length]=0;
            char *tail;double number=strtod(token,&tail);
            if(tail!=token&&!*tail&&isfinite(number)){SETFLOAT(atoms+count,(t_float)number);}else{SETSYMBOL(atoms+count,gensym(token));}
            count++;freebytes(token,length+1);
        }
        pos+=length+(step&&end?step:0);if(step&&!end)break;
    }
    outlet_list(x->object.ob_outlet,&s_list,count,atoms);freebytes(atoms,(size+1)*sizeof(t_atom));
}
static void *split_new(t_symbol *s,int count,t_atom *args){
    (void)s;t_gpui_split *x=(t_gpui_split *)pd_new(split_class);x->delimiter=gensym(" ");
    if(count){char text[128];atom_string(args,text,sizeof(text));x->delimiter=gensym(text);}
    inlet_new(&x->object,&x->object.ob_pd,&s_symbol,gensym("delimiter"));outlet_new(&x->object,&s_list);return x;
}

/* The native editor dispatches a bang/click explicitly. This deliberately does
   not modify Pd's global canvas click methods like the excluded GPL object. */
typedef struct {t_object object;} t_gpui_click;
static t_class *click_class;
static void click_bang(t_gpui_click *x){outlet_bang(x->object.ob_outlet);}
static void *click_new(t_floatarg depth){(void)depth;t_gpui_click *x=(t_gpui_click *)pd_new(click_class);outlet_new(&x->object,&s_bang);return x;}

/* Karplus-Strong compatibility voice. Independent simple LCG excitation and
   averaged feedback; its timbre intentionally differs from ELSE's pluck~. */
typedef struct {t_float *buffer;int index,period,excitation_left;float previous_gate,lowpass,excitation_amp;uint32_t seed;} t_gpui_string;
typedef struct {t_object object;t_float frequency;t_gpui_string *voices;int channels,capacity,input_noise,pending_bang,midi,midi_active,list_active,freq_connected,gate_connected;int inlet_channels[5];t_canvas *canvas;double rate;float list_frequency,amplitude;} t_gpui_pluck;
static t_class *pluck_class;
extern int magic_inlet_connection(t_object *,t_glist *,int,t_symbol *);
static float pluck_noise(t_gpui_string *x){x->seed=1664525u*x->seed+1013904223u;return (float)(x->seed>>8)*(2.f/16777216.f)-1.f;}
static float pluck_sample(t_sample *samples,int channel,int channels,int n,int i){return samples[(channels==1?0:channel)*n+i];}
static t_int *pluck_perform(t_int *w){
    t_gpui_pluck *x=(t_gpui_pluck *)w[1];int n=(int)w[2];t_sample *freq=(t_sample *)w[3],*gate=(t_sample *)w[4],*decay=(t_sample *)w[5],*cutoff=(t_sample *)w[6],*external=(t_sample *)w[7],*out=(t_sample *)w[8];
    int pending=x->pending_bang;x->pending_bang=0;
    int control=x->list_active&&(x->midi_active||(!x->freq_connected&&!x->gate_connected));
    for(int ch=0;ch<x->channels;ch++){t_gpui_string *v=x->voices+ch;
      for(int i=0;i<n;i++){
        float g=control?0:pluck_sample(gate,ch,x->inlet_channels[1],n,i);if(!isfinite(g))g=0;
        int bang=pending&&i==0;
        double f=control?x->list_frequency:pluck_sample(freq,ch,x->inlet_channels[0],n,i);
        if(!isfinite(f))f=0;else if(x->midi)f=440*pow(2,(f-69)/12);
        if((bang||(g!=0&&v->previous_gate==0))&&f>=1){
            f=fmin(x->rate*0.45,f);
            v->period=(int)(x->rate/f);if(v->period>x->capacity)v->period=x->capacity;if(v->period<2)v->period=2;
            float amp=bang?x->amplitude:fmax(-1,fmin(g,1));
            for(int j=0;j<v->period;j++)v->buffer[j]=x->input_noise?0:pluck_noise(v)*amp;v->excitation_left=x->input_noise?v->period:0;v->excitation_amp=amp;v->index=0;v->lowpass=0;
        }
        float value=v->buffer[v->index];int next=(v->index+1)%v->period;
        if(v->excitation_left>0){value=pluck_sample(external,ch,x->inlet_channels[4],n,i)*v->excitation_amp;if(!isfinite(value))value=0;v->excitation_left--;}
        double ms=pluck_sample(decay,ch,x->inlet_channels[2],n,i);if(!isfinite(ms))ms=0;
        double feedback=ms==0?0:copysign(pow(0.001,(double)v->period/(x->rate*fmax(1,fabs(ms))*0.001)),ms);
        double hz=pluck_sample(cutoff,ch,x->inlet_channels[3],n,i);hz=isfinite(hz)?fmax(20,fmin(x->rate*0.45,hz)):8000;
        double alpha=exp(-6.283185307179586*hz/x->rate);
        v->lowpass=(float)(alpha*v->lowpass+(1-alpha)*0.5*(value+v->buffer[next]));
        v->buffer[v->index]=(float)(feedback*v->lowpass);out[ch*n+i]=f>=1?value:0;v->index=next;v->previous_gate=g;
      }
    }return w+9;
}
static void pluck_free_voices(t_gpui_pluck *x){for(int i=0;i<x->channels;i++)freebytes(x->voices[i].buffer,x->capacity*sizeof(t_float));freebytes(x->voices,x->channels*sizeof(*x->voices));x->voices=0;x->channels=0;}
static void pluck_dsp(t_gpui_pluck *x,t_signal **signals){
    x->rate=signals[0]->s_sr;
    int channels=signals[0]->s_nchans,capacity=(int)ceil(x->rate);if(capacity<2)capacity=2;
    if(channels!=x->channels||capacity!=x->capacity){pluck_free_voices(x);x->channels=channels;x->capacity=capacity;x->voices=getbytes(channels*sizeof(*x->voices));memset(x->voices,0,channels*sizeof(*x->voices));for(int ch=0;ch<channels;ch++){t_gpui_string *v=x->voices+ch;v->buffer=getbytes(capacity*sizeof(t_float));memset(v->buffer,0,capacity*sizeof(t_float));v->period=2;v->seed=1+ch*1319u;}}
    signal_setmultiout(&signals[x->input_noise?5:4],channels);
    x->freq_connected=magic_inlet_connection(&x->object,x->canvas,0,&s_signal);x->gate_connected=magic_inlet_connection(&x->object,x->canvas,1,&s_signal);
    for(int i=0;i<(x->input_noise?5:4);i++){x->inlet_channels[i]=signals[i]->s_nchans;if(i&&signals[i]->s_nchans!=1&&signals[i]->s_nchans!=channels){pd_error(x,"pluck~: secondary channel count must match frequency input");dsp_add_zero(signals[x->input_noise?5:4]->s_vec,channels*signals[0]->s_n);return;}}
    dsp_add(pluck_perform,8,x,signals[0]->s_n,signals[0]->s_vec,signals[1]->s_vec,signals[2]->s_vec,signals[3]->s_vec,x->input_noise?signals[4]->s_vec:signals[1]->s_vec,signals[x->input_noise?5:4]->s_vec);
}
static void pluck_bang(t_gpui_pluck *x){x->pending_bang=1;}
static void pluck_clear(t_gpui_pluck *x){for(int ch=0;ch<x->channels;ch++){t_gpui_string *v=x->voices+ch;memset(v->buffer,0,x->capacity*sizeof(t_float));v->lowpass=0;v->previous_gate=0;v->excitation_left=0;}x->pending_bang=0;}
static void pluck_midi(t_gpui_pluck *x,t_floatarg f){x->midi=f!=0;}
static void pluck_midi_active(t_gpui_pluck *x,t_floatarg f){x->midi_active=f!=0;}
static void pluck_list(t_gpui_pluck *x,t_symbol *s,int count,t_atom *a){(void)s;if(count<2||a[0].a_type!=A_FLOAT||a[1].a_type!=A_FLOAT||((x->freq_connected||x->gate_connected)&&!x->midi_active))return;x->list_frequency=atom_getfloat(a);x->amplitude=fmax(0,fmin(1,atom_getfloat(a+1)/127));x->list_active=1;if(x->amplitude>0)x->pending_bang=1;}
static void pluck_free(t_gpui_pluck *x){pluck_free_voices(x);}
static void *pluck_new(t_symbol *s,int count,t_atom *args){
    (void)s;t_gpui_pluck *x=(t_gpui_pluck *)pd_new(pluck_class);x->canvas=canvas_getcurrent();x->rate=44100;x->amplitude=1;
    int first=0;while(first<count&&args[first].a_type==A_SYMBOL){const char *flag=atom_getsymbol(args+first)->s_name;if(!strcmp(flag,"-in"))x->input_noise=1;else if(!strcmp(flag,"-midi"))x->midi=1;else if(!strcmp(flag,"-midi_active"))x->midi=x->midi_active=1;else{pd_error(x,"pluck~: unknown flag %s",flag);pd_free(&x->object.ob_pd);return 0;}first++;}
    x->frequency=count>first?atom_getfloat(args+first):220;
    float decay=count>first+1?atom_getfloat(args+first+1):1000,cutoff=count>first+2?atom_getfloat(args+first+2):8000;
    signalinlet_new(&x->object,0);signalinlet_new(&x->object,decay);signalinlet_new(&x->object,cutoff);if(x->input_noise)signalinlet_new(&x->object,0);outlet_new(&x->object,&s_signal);return x;
}

typedef struct {t_object object;t_symbol *channel;} t_gpui_pvoc_name;
static t_class *gpui_pvoc_name_class;
static void gpui_pvoc_name_symbol(t_gpui_pvoc_name*x,t_symbol*s){char name[MAXPDSTRING];snprintf(name,sizeof(name),"%s-%s",s->s_name,x->channel->s_name);t_atom a;SETSYMBOL(&a,gensym(name));outlet_anything(x->object.ob_outlet,gensym("set"),1,&a);}
static void *gpui_pvoc_name_new(t_symbol *channel){t_gpui_pvoc_name*x=(t_gpui_pvoc_name*)pd_new(gpui_pvoc_name_class);x->channel=channel;outlet_new(&x->object,0);return x;}
extern void gpui_else_display_setup(void);
extern void gpui_else_range_setup(void);
extern void gpui_else_canvas_setup(void);
extern void gpui_gstreamer_setup(void);
extern void gpui_else_slider2d_setup(void);
void gpui_else_compat_setup(void){
    gpui_gstreamer_setup();
    gpui_else_slider2d_setup();
    gpui_else_canvas_setup();
    gpui_else_display_setup();
    gpui_else_range_setup();
    gpui_pvoc_name_class=class_new(gensym("gpui/pvoc-array-name"),(t_newmethod)gpui_pvoc_name_new,0,sizeof(t_gpui_pvoc_name),CLASS_DEFAULT,A_DEFSYM,0);
    class_addsymbol(gpui_pvoc_name_class,gpui_pvoc_name_symbol);

    split_class=class_new(gensym("separate"),(t_newmethod)split_new,0,sizeof(t_gpui_split),0,A_GIMME,0);
    class_addsymbol(split_class,split_symbol);class_addmethod(split_class,(t_method)split_delimiter,gensym("delimiter"),A_SYMBOL,0);
    click_class=class_new(gensym("click"),(t_newmethod)click_new,0,sizeof(t_gpui_click),0,A_DEFFLOAT,0);class_addbang(click_class,click_bang);class_addmethod(click_class,(t_method)click_bang,gensym("click"),0);
    pluck_class=class_new(gensym("pluck~"),(t_newmethod)pluck_new,(t_method)pluck_free,sizeof(t_gpui_pluck),CLASS_MULTICHANNEL,A_GIMME,0);CLASS_MAINSIGNALIN(pluck_class,t_gpui_pluck,frequency);class_addbang(pluck_class,pluck_bang);class_addlist(pluck_class,pluck_list);class_addmethod(pluck_class,(t_method)pluck_midi,gensym("midi"),A_FLOAT,0);class_addmethod(pluck_class,(t_method)pluck_midi_active,gensym("midi_active"),A_FLOAT,0);class_addmethod(pluck_class,(t_method)pluck_dsp,gensym("dsp"),A_CANT,0);class_addmethod(pluck_class,(t_method)pluck_clear,gensym("clear"),0);
}


#include "random.h"
int random_get_id(void){static int id;return ++id;}
void random_init(t_random_state *r,int seed){r->s1=(uint32_t)seed+1;r->s2=0;r->s3=0;}
int get_seed(t_symbol *s,int count,t_atom *args,int id){(void)s;return count&&args->a_type==A_FLOAT?(int)atom_getfloat(args):id;}
uint32_t random_trand(uint32_t *a,uint32_t *b,uint32_t *c){(void)b;(void)c;*a=*a*1664525u+1013904223u;return *a;}
float random_frand(uint32_t *a,uint32_t *b,uint32_t *c){return (float)((random_trand(a,b,c)>>8)*(2.0/16777216.0)-1.0);}
