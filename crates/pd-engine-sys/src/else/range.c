/* MIT. Native range control adapter built from two vanilla Pd sliders. */
#include "m_pd.h"
#include "g_canvas.h"
#include <stdio.h>
#include <math.h>
typedef struct {t_object object;t_canvas*canvas;t_symbol*sliders[2],*send,*receive;float min,max,low,high;int width,height,emitting;} t_range;
static t_class*range_class;
static float clamp(float f,float lo,float hi){return !isfinite(f)?lo:f<lo?lo:f>hi?hi:f;}
static void ui(t_range*x,int which,const char*method,int n,t_atom*a){t_symbol*s=x->sliders[which];if(s->s_thing)pd_typedmess(s->s_thing,gensym(method),n,a);}
static void refresh(t_range*x){t_atom a;SETFLOAT(&a,x->low);ui(x,0,"set",1,&a);SETFLOAT(&a,x->high);ui(x,1,"set",1,&a);}
static void emit(t_range*x){if(x->emitting)return;x->emitting=1;t_atom a[2];SETFLOAT(a,x->low);SETFLOAT(a+1,x->high);outlet_list(x->object.ob_outlet,&s_list,2,a);if(x->send!=&s_&&x->send!=x->receive&&x->send->s_thing)pd_list(x->send->s_thing,&s_list,2,a);x->emitting=0;}
static void low(t_range*x,t_floatarg f){x->low=clamp(f,x->min,x->high);refresh(x);emit(x);}
static void high(t_range*x,t_floatarg f){x->high=clamp(f,x->low,x->max);refresh(x);emit(x);}
static void set(t_range*x,t_symbol*s,int n,t_atom*a){(void)s;if(n<2)return;float lo=atom_getfloat(a),hi=atom_getfloat(a+1);if(lo>hi){float swap=lo;lo=hi;hi=swap;}x->low=clamp(lo,x->min,x->max);x->high=clamp(hi,x->low,x->max);refresh(x);}
static void list(t_range*x,t_symbol*s,int n,t_atom*a){set(x,s,n,a);emit(x);}
static void load(t_range*x,t_floatarg phase){if(phase!=LB_LOAD)return;t_atom a[9];for(int i=0;i<2;i++){
    SETFLOAT(a,x->min);SETFLOAT(a+1,x->max);ui(x,i,"range",2,a);
    SETFLOAT(a,x->width);SETFLOAT(a+1,(x->height-1)/2);ui(x,i,"size",2,a);
    SETFLOAT(a,0);SETFLOAT(a+1,i?x->height/2:0);ui(x,i,"pos",2,a);
}float coords[]={0,1,1,-1,x->width,x->height,2,0,0};for(int i=0;i<9;i++)SETFLOAT(a+i,coords[i]);pd_typedmess((t_pd*)x->canvas,gensym("coords"),9,a);refresh(x);}
static void *new_range(t_floatarg id){t_range*x=(t_range*)pd_new(range_class);x->canvas=canvas_getrootfor(canvas_getcurrent());x->send=x->receive=&s_;x->width=135;x->height=17;x->max=1;
    char name[64];for(int i=0;i<2;i++){snprintf(name,sizeof(name),"%d-range-%d",(int)id,i);x->sliders[i]=gensym(name);}
    int n;t_atom*a;canvas_setcurrent(x->canvas);canvas_getargs(&n,&a);canvas_unsetcurrent(x->canvas);
    if(n>0)x->width=(int)clamp(atom_getfloat(a),24,1000);if(n>1)x->height=(int)clamp(atom_getfloat(a+1),17,200);
    if(n>2)x->min=atom_getfloat(a+2);if(n>3)x->max=atom_getfloat(a+3);if(!isfinite(x->min)||!isfinite(x->max)||x->max<=x->min){x->min=0;x->max=1;}
    x->low=x->min;x->high=x->max;
    if(n>11&&a[11].a_type==A_SYMBOL&&atom_getsymbol(a+11)!=gensym("empty"))x->send=atom_getsymbol(a+11);
    if(n>12&&a[12].a_type==A_SYMBOL&&atom_getsymbol(a+12)!=gensym("empty"))x->receive=atom_getsymbol(a+12);
    if(x->receive!=&s_)pd_bind(&x->object.ob_pd,x->receive);outlet_new(&x->object,&s_list);return x;
}
static void free_range(t_range*x){if(x->receive!=&s_)pd_unbind(&x->object.ob_pd,x->receive);}
void gpui_else_range_setup(void){range_class=class_new(gensym("gpui/range-state"),(t_newmethod)new_range,(t_method)free_range,sizeof(t_range),CLASS_DEFAULT,A_FLOAT,0);class_addlist(range_class,list);class_addbang(range_class,emit);class_addmethod(range_class,(t_method)set,gensym("set"),A_GIMME,0);class_addmethod(range_class,(t_method)low,gensym("low"),A_FLOAT,0);class_addmethod(range_class,(t_method)high,gensym("high"),A_FLOAT,0);class_addmethod(range_class,(t_method)load,gensym("loadbang"),A_DEFFLOAT,0);}
