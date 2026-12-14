/* MIT. Multichannel control-to-signal ramps for the embedded ELSE host.
 * Included in generated replacements for the two legacy mono source files. */
#include "m_pd.h"
#include "g_canvas.h"
#include <math.h>
#ifdef GPUI_F2S_ALIAS
#define RAMP_NAME "f2s~"
#define RAMP_SETUP f2s_tilde_setup
#else
#define RAMP_NAME "float2sig~"
#define RAMP_SETUP float2sig_tilde_setup
#endif
#define RAMP_MAX 1024
typedef struct {t_object object;t_float ms;float rate;int channels;float value[RAMP_MAX],target[RAMP_MAX],step[RAMP_MAX];int remaining[RAMP_MAX];} t_ramp_mc;
static t_class *ramp_class;
static void ramp_values(t_ramp_mc*x,int ac,t_atom*av,int immediate){
    if(ac<1||ac>RAMP_MAX){pd_error(x,RAMP_NAME ": expected 1 to 1024 values");return;}
    for(int i=0;i<ac;i++)if(av[i].a_type!=A_FLOAT||!isfinite(atom_getfloat(av+i))){pd_error(x,RAMP_NAME ": expected finite floats");return;}
    int previous=x->channels;x->channels=ac;
    double duration=isfinite(x->ms)&&x->ms>0?x->ms*x->rate*0.001:0;
    int n=duration>2147483647.?2147483647:(int)duration;
    for(int i=0;i<ac;i++){
        if(i>=previous)x->value[i]=0;
        x->target[i]=atom_getfloat(av+i);x->remaining[i]=immediate?0:n;
        x->step[i]=n>0?(x->target[i]-x->value[i])/n:0;
        if(immediate||!n)x->value[i]=x->target[i];
    }
    if(previous!=ac)canvas_update_dsp();
}
static void ramp_list(t_ramp_mc*x,t_symbol*s,int ac,t_atom*av){(void)s;ramp_values(x,ac,av,0);}
static void ramp_set(t_ramp_mc*x,t_symbol*s,int ac,t_atom*av){(void)s;ramp_values(x,ac,av,1);}
static void ramp_float(t_ramp_mc*x,t_floatarg f){t_atom a;SETFLOAT(&a,f);ramp_values(x,1,&a,0);}
static t_int *ramp_perform(t_int*w){
    t_ramp_mc*x=(t_ramp_mc*)w[1];int n=(int)w[2];t_sample*out=(t_sample*)w[3];
    for(int c=0;c<x->channels;c++)for(int i=0;i<n;i++){
        if(x->remaining[c]>0){x->value[c]+=x->step[c];if(!--x->remaining[c])x->value[c]=x->target[c];}
        out[c*n+i]=x->value[c];
    }return w+4;
}
static void ramp_dsp(t_ramp_mc*x,t_signal**sp){x->rate=sp[0]->s_sr;signal_setmultiout(&sp[0],x->channels);dsp_add(ramp_perform,3,x,sp[0]->s_n,sp[0]->s_vec);}
static void *ramp_new(t_symbol*s,int ac,t_atom*av){
    (void)s;t_ramp_mc*x=(t_ramp_mc*)pd_new(ramp_class);x->rate=sys_getsr();x->ms=ac?atom_getfloat(av):10;x->channels=1;
    if(ac>1){int n=ac-1;if(n>RAMP_MAX)n=RAMP_MAX;x->channels=n;for(int i=0;i<n;i++)x->value[i]=x->target[i]=atom_getfloat(av+i+1);}
    floatinlet_new(&x->object,&x->ms);outlet_new(&x->object,&s_signal);return x;
}
void RAMP_SETUP(void){ramp_class=class_new(gensym(RAMP_NAME),(t_newmethod)ramp_new,0,sizeof(t_ramp_mc),CLASS_MULTICHANNEL,A_GIMME,0);class_addfloat(ramp_class,ramp_float);class_addlist(ramp_class,ramp_list);class_addmethod(ramp_class,(t_method)ramp_set,gensym("set"),A_GIMME,0);class_addmethod(ramp_class,(t_method)ramp_dsp,gensym("dsp"),A_CANT,0);}
