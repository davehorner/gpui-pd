/* MIT. Host implementation of the documented loadmess interface.
 * Uses vanilla Pd atoms, clocks and loadbang; no IEM-derived code is included. */
#include "m_pd.h"
#include "g_canvas.h"
#include "s_stuff.h"
#include "z_libpd.h"
#include <string.h>
#include <math.h>
#include <stdlib.h>

typedef struct {
    t_object object;
    t_binbuf *message;
    t_clock *clock;
    int defer;
} t_gpui_loadmess;
static t_class *loadmess_class;
typedef struct _gpui_active {
    t_object object;t_canvas *canvas;t_pdinstance *instance;int value;struct _gpui_active *next;
} t_gpui_active;
static t_class *active_class;
static t_gpui_active *active_objects;
void gpui_cyclone_active_focus(void *canvas,int focused){
    t_pdinstance *instance=libpd_this_instance();
    for(t_gpui_active *x=active_objects;x;){t_gpui_active *next=x->next;
        if(x->instance==instance){int value=focused&&x->canvas==canvas;
            if(value!=x->value){x->value=value;outlet_float(x->object.ob_outlet,value);}}
        x=next;
    }
}
static void *active_new(void){
    t_gpui_active*x=(t_gpui_active*)pd_new(active_class);x->canvas=canvas_getcurrent();x->instance=libpd_this_instance();
    outlet_new(&x->object,&s_float);x->next=active_objects;active_objects=x;return x;
}
static void active_free(t_gpui_active*x){t_gpui_active**p=&active_objects;while(*p&&*p!=x)p=&(*p)->next;if(*p)*p=x->next;}
static void loadmess_output(t_gpui_loadmess*x){
    int count=binbuf_getnatom(x->message);t_atom*args=binbuf_getvec(x->message);
    if(!count)outlet_bang(x->object.ob_outlet);
    else if(args->a_type==A_SYMBOL){
        t_symbol*selector=atom_getsymbol(args);
        if(selector==&s_symbol&&count==2)outlet_symbol(x->object.ob_outlet,atom_getsymbol(args+1));
        else if(selector==&s_float&&count==2)outlet_float(x->object.ob_outlet,atom_getfloat(args+1));
        else if(selector==&s_bang)outlet_bang(x->object.ob_outlet);
        else if(selector==&s_list)outlet_list(x->object.ob_outlet,&s_list,count-1,args+1);
        else outlet_anything(x->object.ob_outlet,selector,count-1,args+1);
    }else if(count==1)outlet_float(x->object.ob_outlet,atom_getfloat(args));
    else outlet_list(x->object.ob_outlet,&s_list,count,args);
}
static void loadmess_set(t_gpui_loadmess*x,t_symbol*s,int n,t_atom*a){
    (void)s;binbuf_clear(x->message);binbuf_add(x->message,n,a);
}
static void loadmess_load(t_gpui_loadmess*x,t_floatarg phase){
    if(phase!=LB_LOAD||sys_noloadbang)return;
    if(x->defer)clock_delay(x->clock,0);else loadmess_output(x);
}
static void loadmess_click(t_gpui_loadmess*x,t_floatarg a,t_floatarg b,t_floatarg c,t_floatarg d,t_floatarg e){
    (void)a;(void)b;(void)c;(void)d;(void)e;loadmess_output(x);
}
static void *loadmess_new(t_symbol*s,int n,t_atom*a){
    (void)s;t_gpui_loadmess*x=(t_gpui_loadmess*)pd_new(loadmess_class);
    x->message=binbuf_new();x->clock=clock_new(x,(t_method)loadmess_output);outlet_new(&x->object,0);
    for(int i=0;i<n;i++){
        if(a[i].a_type==A_SYMBOL&&!strcmp(atom_getsymbol(a+i)->s_name,"@defer")&&i+1<n){x->defer=atom_getfloat(a+(++i))!=0;}
        else binbuf_add(x->message,1,a+i);
    }
    return x;
}
static void loadmess_free(t_gpui_loadmess*x){clock_free(x->clock);binbuf_free(x->message);}

typedef struct _gpui_pak t_gpui_pak;
typedef struct {t_pd pd;t_gpui_pak *owner;int index;} t_pak_port;
struct _gpui_pak {t_object object;int count;t_atom *values;char *types;t_pak_port **ports;};
static t_class *pak_class,*pak_port_class;
static void pak_output(t_pak_port*p){t_gpui_pak*x=p->owner;outlet_list(x->object.ob_outlet,&s_list,x->count,x->values);}
static void pak_store(t_pak_port*p,int n,t_atom*a,int emit){
    t_gpui_pak*x=p->owner;
    for(int i=0;i<n&&i+p->index<x->count;i++){
        int j=i+p->index;
        if(x->types[j]=='s')SETSYMBOL(x->values+j,a[i].a_type==A_SYMBOL?atom_getsymbol(a+i):&s_);
        else {float f=atom_getfloat(a+i);if(x->types[j]=='i')f=truncf(f);SETFLOAT(x->values+j,f);}
    }
    if(emit)pak_output(p);
}
static void pak_float(t_pak_port*p,t_floatarg f){t_atom a;SETFLOAT(&a,f);pak_store(p,1,&a,1);}
static void pak_symbol(t_pak_port*p,t_symbol*s){t_atom a;SETSYMBOL(&a,s);pak_store(p,1,&a,1);}
static void pak_list(t_pak_port*p,t_symbol*s,int n,t_atom*a){(void)s;pak_store(p,n,a,1);}
static void pak_set(t_pak_port*p,t_symbol*s,int n,t_atom*a){(void)s;pak_store(p,n,a,0);}
static void pak_anything(t_pak_port*p,t_symbol*s,int n,t_atom*a){
    t_binbuf*b=binbuf_new();t_atom first;SETSYMBOL(&first,s);binbuf_add(b,1,&first);binbuf_add(b,n,a);
    pak_store(p,n+1,binbuf_getvec(b),1);binbuf_free(b);
}
static void pak_free(t_gpui_pak*x){
    for(int i=0;i<x->count;i++)if(x->ports[i])pd_free((t_pd*)x->ports[i]);
    free(x->values);free(x->types);free(x->ports);
}
static void *pak_new(t_symbol*s,int n,t_atom*a){
    (void)s;int count=n?n:2;
    if(count>1024){pd_error(0,"cyclone/pak: maximum 1024 inlets");return 0;}
    t_gpui_pak*x=(t_gpui_pak*)pd_new(pak_class);x->count=count;
    x->values=calloc(count,sizeof(t_atom));x->types=calloc(count,1);x->ports=calloc(count,sizeof(t_pak_port*));
    if(!x->values||!x->types||!x->ports){pd_error(x,"cyclone/pak: allocation failed");x->count=0;pd_free((t_pd*)x);return 0;}
    for(int i=0;i<count;i++){
        x->types[i]='i';SETFLOAT(x->values+i,0);
        if(n&&a[i].a_type==A_FLOAT){x->types[i]='f';x->values[i]=a[i];}
        else if(n){t_symbol*value=atom_getsymbol(a+i);
            if(value==gensym("f"))x->types[i]='f';
            else if(value!=gensym("i")){x->types[i]='s';SETSYMBOL(x->values+i,value);}
        }
        t_pak_port*p=x->ports[i]=(t_pak_port*)pd_new(pak_port_class);if(!p){pd_error(x,"cyclone/pak: allocation failed");pd_free((t_pd*)x);return 0;}p->owner=x;p->index=i;
        inlet_new(&x->object,(t_pd*)p,0,0);
    }
    outlet_new(&x->object,&s_list);return x;
}
void gpui_cyclone_compat_setup(void){
    active_class=class_new(gensym("cyclone/active"),(t_newmethod)active_new,(t_method)active_free,sizeof(t_gpui_active),CLASS_NOINLET,0);
    loadmess_class=class_new(gensym("cyclone/loadmess"),(t_newmethod)loadmess_new,(t_method)loadmess_free,sizeof(t_gpui_loadmess),CLASS_DEFAULT,A_GIMME,0);
    class_addbang(loadmess_class,loadmess_output);
    class_addmethod(loadmess_class,(t_method)loadmess_set,gensym("set"),A_GIMME,0);
    class_addmethod(loadmess_class,(t_method)loadmess_load,gensym("loadbang"),A_DEFFLOAT,0);
    class_addmethod(loadmess_class,(t_method)loadmess_click,gensym("click"),A_FLOAT,A_FLOAT,A_FLOAT,A_FLOAT,A_FLOAT,0);
    pak_port_class=class_new(gensym("gpui/cyclone-pak-port"),0,0,sizeof(t_pak_port),CLASS_PD,0);
    class_addbang(pak_port_class,pak_output);class_addfloat(pak_port_class,pak_float);class_addsymbol(pak_port_class,pak_symbol);
    class_addlist(pak_port_class,pak_list);class_addanything(pak_port_class,pak_anything);
    class_addmethod(pak_port_class,(t_method)pak_set,gensym("set"),A_GIMME,0);
    pak_class=class_new(gensym("cyclone/pak"),(t_newmethod)pak_new,(t_method)pak_free,sizeof(t_gpui_pak),CLASS_NOINLET,A_GIMME,0);
    class_addcreator((t_newmethod)pak_new,gensym("pak"),A_GIMME,0);
}
