/* Copyright (c) 2026 David Horner. MIT, see LICENSE-MIT.txt.
   Host-native canvas observers, implemented from the public ELSE help API.
   No Tcl interpreter, global Pd method replacement or GPL dependency. */
#include "m_pd.h"
#include "g_canvas.h"
#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
#include <math.h>

enum { NAME, POS, GOP, BOUNDS, VIS, ACTIVE, MOUSE, GLOBAL_MOUSE, COUNT };
static t_class *classes[COUNT];
typedef struct _alias {t_canvas *canvas;t_symbol *symbol;int references,owned;struct _alias *next;} t_alias;
static t_alias *aliases;
typedef struct {t_object obj;int kind,depth,env,position,edit_output,name_mode,edit,visible,active,seen; t_float bounds[4],last_x,last_y,zero_x,zero_y;t_canvas *origin,*target,*anchor;t_symbol *bus,*window,*focused;t_outlet *out[5];t_alias *alias;} t_observer;
static t_canvas *root(t_canvas *canvas){while(canvas->gl_owner)canvas=canvas->gl_owner;return canvas;}
static t_symbol *window_name(t_canvas *canvas){char name[80];snprintf(name,sizeof(name),".x%" PRIxPTR ".c",(uintptr_t)canvas);return gensym(name);}
static t_symbol *bus_name(t_canvas *canvas){char name[80];snprintf(name,sizeof(name),"__gpui_else_canvas_%" PRIxPTR,(uintptr_t)root(canvas));return gensym(name);}
static t_alias *retain_alias(t_canvas *canvas){
    for(t_alias *alias=aliases;alias;alias=alias->next)if(alias->canvas==canvas){alias->references++;return alias;}
    t_alias *alias=getbytes(sizeof(*alias));alias->canvas=canvas;alias->symbol=window_name(canvas);alias->references=1;alias->owned=alias->symbol->s_thing==0;
    if(alias->owned)pd_bind(&canvas->gl_pd,alias->symbol);alias->next=aliases;aliases=alias;return alias;
}
static void release_alias(t_alias *alias){if(!alias||--alias->references)return;if(alias->owned)pd_unbind(&alias->canvas->gl_pd,alias->symbol);t_alias **entry=&aliases;while(*entry&&*entry!=alias)entry=&(*entry)->next;if(*entry)*entry=alias->next;freebytes(alias,sizeof(*alias));}
static int depth_value(t_float value){return !isfinite(value)||value<0?0:value>128?128:(int)value;}
static void target(t_observer *x){
    t_canvas *canvas=x->env?canvas_getrootfor(x->origin):x->origin;x->anchor=canvas;
    for(int depth=x->depth;depth&&canvas->gl_owner;depth--){x->anchor=canvas;canvas=x->env?canvas_getrootfor(canvas->gl_owner):canvas->gl_owner;}
    release_alias(x->alias);x->target=canvas;x->alias=retain_alias(canvas);x->window=window_name(canvas);
}
static void bang(t_observer *x){
    t_atom values[7];
    switch(x->kind){
    case NAME:outlet_symbol(x->out[0],x->window);break;
    case POS:SETFLOAT(values,x->target->gl_owner?x->target->gl_obj.te_xpix:0);SETFLOAT(values+1,x->target->gl_owner?x->target->gl_obj.te_ypix:0);outlet_list(x->out[0],&s_list,2,values);break;
    case GOP:{t_canvas *c=x->target;float data[]={c->gl_isgraph,c->gl_pixwidth,c->gl_pixheight,c->gl_xmargin,c->gl_ymargin,c->gl_xmargin+c->gl_pixwidth,c->gl_ymargin+c->gl_pixheight};for(int i=0;i<7;i++)SETFLOAT(values+i,data[i]);outlet_list(x->out[0],&s_list,7,values);break;}
    case VIS:outlet_float(x->out[0],x->visible);break;
    default:break;
    }
}
static void set_depth(t_observer *x,t_floatarg value){if(x->kind==NAME){x->depth=depth_value(value);target(x);}}
static void zero(t_observer *x){x->zero_x=x->last_x;x->zero_y=x->last_y;}
static void reset(t_observer *x){x->zero_x=x->zero_y=0;}
static void focus(t_observer *x,t_symbol *name,t_floatarg active){
    if(x->kind!=ACTIVE)return;
    if(x->name_mode){if(active&&x->focused!=name){x->focused=name;outlet_symbol(x->out[0],name);}else if(!active&&x->focused==name)x->focused=0;}
    else{int value=active&&name==x->window;if(value!=x->active){x->active=value;outlet_float(x->out[0],value);}}
}
static void state(t_observer *x,t_symbol *selector,int count,t_atom *args){
    (void)selector;if(count!=8)return;
    t_symbol *name=atom_getsymbol(args);int is_target=name==x->window;int active=atom_getfloat(args+1)!=0,visible=atom_getfloat(args+2)!=0,editing=atom_getfloat(args+3)!=0;
    if(x->kind==ACTIVE){focus(x,name,active);return;}
    if(!is_target)return;
    int prior=x->visible,changed=!x->seen;x->visible=visible;x->edit=editing;x->seen=1;
    for(int i=0;i<4;i++){t_float value=atom_getfloat(args+4+i);changed|=value!=x->bounds[i];x->bounds[i]=value;}
    if(x->kind==VIS&&prior!=visible)outlet_float(x->out[0],visible);
    else if(x->kind==BOUNDS&&changed){t_atom values[4];for(int i=0;i<4;i++)SETFLOAT(values+i,x->bounds[i]);outlet_list(x->out[0],&s_list,4,values);}
}
static void mouse(t_observer *x,t_symbol *selector,int count,t_atom *args){
    (void)selector;if(count!=9||!(x->kind==MOUSE||x->kind==GLOBAL_MOUSE))return;
    int global=x->kind==GLOBAL_MOUSE;if(!global&&atom_getsymbol(args)!=x->window)return;
    int phase=(int)atom_getfloat(args+1),button=(int)atom_getfloat(args+4);
    float px=atom_getfloat(args+(global?5:2)),py=atom_getfloat(args+(global?6:3));
    if(!global&&x->position){px-=x->anchor->gl_obj.te_xpix;py-=x->anchor->gl_obj.te_ypix;}
    x->last_x=px;x->last_y=py;if(!global&&x->edit&&!x->edit_output)return;
    if(phase==3){if(global){outlet_float(x->out[4],atom_getfloat(args+7));outlet_float(x->out[3],atom_getfloat(args+8));}return;}
    if(phase==0&&button!=1)return;
    if(phase==0||phase==1){outlet_float(x->out[2],py-x->zero_y);outlet_float(x->out[1],px-x->zero_x);}
    if(phase==0||phase==2)outlet_float(x->out[0],phase==0);
}
static void cleanup(t_observer *x){pd_unbind(&x->obj.ob_pd,x->bus);release_alias(x->alias);}
static void *create(t_symbol *name,int count,t_atom *args){
    const char *short_name=strrchr(name->s_name,'/');short_name=short_name?short_name+1:name->s_name;
    const char *names[]={"canvas.name","canvas.pos","canvas.gop","canvas.bounds","canvas.vis","canvas.active","canvas.mouse","mouse"};int kind=0;
    while(kind<COUNT&&strcmp(short_name,names[kind]))kind++;if(kind==COUNT)return 0;
    t_observer *x=(t_observer*)pd_new(classes[kind]);x->kind=kind;x->origin=canvas_getcurrent();int numeric=0;
    for(int i=0;i<count;i++){
        if(args[i].a_type==A_SYMBOL){t_symbol *flag=atom_getsymbol(args+i);if(flag==gensym("-env"))x->env=1;else if(flag==gensym("-name"))x->name_mode=1;else{pd_error(x,"%s: unknown flag %s",short_name,flag->s_name);}}
        else{float value=atom_getfloat(args+i);if(numeric==0)x->depth=depth_value(value);else if(numeric==1)x->position=value!=0;else if(numeric==2)x->edit_output=value!=0;numeric++;}
    }
    target(x);x->edit=x->target->gl_edit;x->bus=bus_name(x->origin);pd_bind(&x->obj.ob_pd,x->bus);
    int outlets=kind==GLOBAL_MOUSE?5:kind==MOUSE?3:1;for(int i=0;i<outlets;i++)x->out[i]=outlet_new(&x->obj,0);return x;
}
void gpui_else_canvas_setup(void){
    const char *names[]={"canvas.name","canvas.pos","canvas.gop","canvas.bounds","canvas.vis","canvas.active","canvas.mouse","mouse"};
    for(int i=0;i<COUNT;i++){
        classes[i]=class_new(gensym(names[i]),(t_newmethod)create,(t_method)cleanup,sizeof(t_observer),i==BOUNDS||i==ACTIVE?CLASS_NOINLET:CLASS_DEFAULT,A_GIMME,0);
        if(i==NAME||i==POS||i==GOP||i==VIS)class_addbang(classes[i],bang);if(i==NAME)class_addfloat(classes[i],set_depth);
        class_addmethod(classes[i],(t_method)focus,gensym("_gpui_focus"),A_SYMBOL,A_FLOAT,0);
        class_addmethod(classes[i],(t_method)state,gensym("_gpui_state"),A_GIMME,0);class_addmethod(classes[i],(t_method)mouse,gensym("_gpui_mouse"),A_GIMME,0);
        if(i==MOUSE||i==GLOBAL_MOUSE){class_addmethod(classes[i],(t_method)zero,gensym("zero"),0);class_addmethod(classes[i],(t_method)reset,gensym("reset"),0);}
        char prefixed[80];snprintf(prefixed,sizeof(prefixed),"else/%s",names[i]);class_addcreator((t_newmethod)create,gensym(prefixed),A_GIMME,0);
    }
}
void gpui_else_canvas_state(t_canvas *canvas,int active,int visible,int editing,float x,float y,float width,float height){
    if(!canvas)return;int old_edit=canvas->gl_edit;canvas->gl_edit=editing!=0;
    t_symbol *bus=bus_name(canvas);if(bus->s_thing){t_atom args[8];SETSYMBOL(args,window_name(canvas));float values[]={active,visible,editing,x,y,x+width,y+height};for(int i=0;i<7;i++)SETFLOAT(args+i+1,values[i]);pd_typedmess(bus->s_thing,gensym("_gpui_state"),8,args);}
    if(old_edit!=canvas->gl_edit){char name[80];snprintf(name,sizeof(name),".x%lx",(unsigned long)canvas);t_symbol *gui=gensym(name);if(gui->s_thing){t_atom value;SETFLOAT(&value,editing);pd_typedmess(gui->s_thing,gensym("editmode"),1,&value);}}
}
void gpui_else_canvas_mouse(t_canvas *canvas,int phase,float x,float y,int button,float screen_x,float screen_y,float dx,float dy){
    if(!canvas)return;t_symbol *bus=bus_name(canvas);if(bus->s_thing){t_atom args[9];SETSYMBOL(args,window_name(canvas));float values[]={phase,x,y,button,screen_x,screen_y,dx,dy};for(int i=0;i<8;i++)SETFLOAT(args+i+1,values[i]);pd_typedmess(bus->s_thing,gensym("_gpui_mouse"),9,args);}
}

void gpui_else_canvas_focus(t_canvas *canvas,int active){
    if(!canvas)return;t_symbol *bus=bus_name(canvas);if(bus->s_thing){t_atom args[2];SETSYMBOL(args,window_name(canvas));SETFLOAT(args+1,active);pd_typedmess(bus->s_thing,gensym("_gpui_focus"),2,args);}
}
