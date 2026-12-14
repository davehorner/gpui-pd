/* MIT. Embedded two-axis slider, compatible with ELSE's saved arguments.
 * GPUI owns painting and pointer capture; no Tcl/Tk or Lua dependency. */
#include "m_pd.h"
#include "g_canvas.h"
#include <math.h>
#include <stdlib.h>
#include <string.h>
typedef struct {t_object object;float width,height,lo[2],hi[2],value[2],last[2];int jump,init,line,grid,circle,mode,clip;unsigned background,foreground,inside; t_symbol *send,*receive; t_clock *clock;} t_slider2d;
static t_class *slider_class,*circle_class;
static t_widgetbehavior slider_widget;
static float clip(float v,float a,float b){return fmaxf(fminf(a,b),fminf(fmaxf(a,b),v));}
static unsigned slider_color(int ac,t_atom*av){if(ac==1&&av->a_type==A_SYMBOL){const char*s=atom_getsymbol(av)->s_name;if(*s=='#')return (unsigned)strtoul(s+1,0,16)&0xffffff;}unsigned c=0;for(int i=0;i<3;i++)c=(c<<8)|(unsigned)clip(atom_getfloatarg(i,ac,av),0,255);return c;}
static void circle_clip(t_slider2d*x){if(!x->circle||!x->clip)return;float p[2];for(int i=0;i<2;i++)p[i]=x->hi[i]!=x->lo[i]?2*(x->value[i]-x->lo[i])/(x->hi[i]-x->lo[i])-1:0;float r=hypotf(p[0],p[1]);if(r>1)for(int i=0;i<2;i++)x->value[i]=x->lo[i]+(p[i]/r+1)*0.5*(x->hi[i]-x->lo[i]);}
static void slider_bang(t_slider2d*x){t_atom a[2];for(int i=0;i<2;i++)SETFLOAT(a+i,x->value[i]);outlet_list(x->object.ob_outlet,&s_list,2,a);if(x->send!=&s_&&x->send->s_thing)pd_list(x->send->s_thing,&s_list,2,a);}
static void slider_set(t_slider2d*x,t_symbol*s,int ac,t_atom*av){(void)s;if(ac!=2||av[0].a_type!=A_FLOAT||av[1].a_type!=A_FLOAT){pd_error(x,"slider2d: expected two coordinates");return;}for(int i=0;i<2;i++)x->value[i]=clip(atom_getfloat(av+i),x->lo[i],x->hi[i]);circle_clip(x);}
static void slider_list(t_slider2d*x,t_symbol*s,int ac,t_atom*av){slider_set(x,s,ac,av);if(ac==2)slider_bang(x);}
static void slider_pointer(t_slider2d*x,t_floatarg phase,t_floatarg px,t_floatarg py){
    if(phase==2)return;
    float p[2]={clip(px,0,x->width),clip(py,0,x->height)},size[2]={x->width,x->height};
    for(int i=0;i<2;i++){
        if(x->jump)x->value[i]=x->lo[i]+p[i]/size[i]*(x->hi[i]-x->lo[i]);
        else if(phase!=0)x->value[i]=clip(x->value[i]+(p[i]-x->last[i])/size[i]*(x->hi[i]-x->lo[i]),x->lo[i],x->hi[i]);
        x->last[i]=p[i];
    }circle_clip(x);slider_bang(x);
}
static void slider_anything(t_slider2d*x,t_symbol*s,int ac,t_atom*av){
    float a=atom_getfloatarg(0,ac,av),b=atom_getfloatarg(1,ac,av);const char*n=s->s_name;
    if(!strcmp(n,"xrange")||!strcmp(n,"yrange")||!strcmp(n,"range")){if(ac!=2)return;for(int i=0;i<2;i++)if(!strcmp(n,"range")||i==(!strcmp(n,"yrange"))){x->lo[i]=a;x->hi[i]=b;x->value[i]=clip(x->value[i],a,b);}}
    else if(!strcmp(n,"jump"))x->jump=a!=0;
    else if(!strcmp(n,"init"))x->init=a!=0;
    else if(!strcmp(n,"line"))x->line=a!=0;
    else if(!strcmp(n,"grid"))x->grid=a!=0;
    else if(!strcmp(n,"bgcolor")){x->background=slider_color(ac,av);if(x->circle)x->inside=x->background;}
    else if(!strcmp(n,"bgcolor1"))x->inside=slider_color(ac,av);
    else if(!strcmp(n,"bgcolor2"))x->background=slider_color(ac,av);
    else if(!strcmp(n,"fgcolor"))x->foreground=slider_color(ac,av);
    else if(!strcmp(n,"mode"))x->mode=(int)clip(a,0,2);
    else if(!strcmp(n,"clip")){x->clip=a!=0;circle_clip(x);}
    else if(!strcmp(n,"width"))x->width=fmaxf(12,a);
    else if(!strcmp(n,"height"))x->height=fmaxf(12,a);
    else if(!strcmp(n,"size"))x->width=x->height=fmaxf(12,a);
    else if(!strcmp(n,"dim")){x->width=fmaxf(12,a);x->height=fmaxf(12,b);}
    else if(!strcmp(n,"send")){x->send=atom_getsymbolarg(0,ac,av);if(x->send==gensym("empty"))x->send=&s_;}
    else if(!strcmp(n,"receive")){if(x->receive!=&s_)pd_unbind(&x->object.ob_pd,x->receive);x->receive=atom_getsymbolarg(0,ac,av);if(x->receive==gensym("empty"))x->receive=&s_;if(x->receive!=&s_)pd_bind(&x->object.ob_pd,x->receive);}
    else pd_error(x,"slider2d: unsupported message %s",n);
}
int gpui_else_slider2d_read(void*object,float*out,int count){t_slider2d*x=object;if(count!=(x->circle?9:6))return -1;for(int i=0;i<2;i++)out[i]=x->hi[i]!=x->lo[i]?(x->value[i]-x->lo[i])/(x->hi[i]-x->lo[i]):0;out[2]=x->line;out[3]=x->grid;out[4]=x->background;out[5]=x->foreground;if(x->circle){out[6]=x->mode;out[7]=x->inside;out[8]=x->clip;}return 0;}
static void slider_rect(t_gobj*z,t_glist*g,int*x1,int*y1,int*x2,int*y2){t_slider2d*x=(t_slider2d*)z;*x1=text_xpix(&x->object,g);*y1=text_ypix(&x->object,g);*x2=*x1+(int)x->width;*y2=*y1+(int)x->height;}
static void slider_delete(t_gobj*z,t_glist*g){canvas_deletelinesfor(g,(t_text*)z);}
static void slider_displace(t_gobj*z,t_glist*g,int dx,int dy){t_text*t=(t_text*)z;t->te_xpix+=dx;t->te_ypix+=dy;canvas_fixlinesfor(g,t);}
static void slider_load(t_slider2d*x){if(x->init)slider_bang(x);}
static void slider_free(t_slider2d*x){clock_free(x->clock);if(x->receive!=&s_)pd_unbind(&x->object.ob_pd,x->receive);}
static void *slider_new(t_symbol*s,int ac,t_atom*av){
    int circle=!strcmp(s->s_name,"circle")||!strcmp(s->s_name,"else/circle");
    t_slider2d*x=(t_slider2d*)pd_new(circle?circle_class:slider_class);x->circle=circle;x->clip=1;x->mode=1;x->grid=circle;x->width=x->height=127;x->hi[0]=x->hi[1]=circle?1:127;x->lo[0]=x->lo[1]=circle?-1:0;x->line=1;x->inside=x->background=0xffffff;x->send=x->receive=&s_;
    if(circle&&ac&&av[0].a_type==A_FLOAT){
        x->width=x->height=fmaxf(12,atom_getfloatarg(0,ac,av));
        for(int i=0;i<2;i++){x->lo[i]=atom_getfloatarg(1+i*2,ac,av);x->hi[i]=atom_getfloatarg(2+i*2,ac,av);}
        x->mode=(int)clip(atom_getfloatarg(5,ac,av),0,2);x->grid=ac>15?atom_getfloatarg(15,ac,av)!=0:1;x->jump=atom_getfloatarg(16,ac,av)!=0;x->init=atom_getfloatarg(17,ac,av)!=0;
        if(ac>=15){x->inside=slider_color(3,av+6);x->background=slider_color(3,av+9);x->foreground=slider_color(3,av+12);}
        for(int i=0;i<2;i++)x->value[i]=clip(x->init?atom_getfloatarg(18+i,ac,av):0,x->lo[i],x->hi[i]);
        if(ac>20)slider_anything(x,gensym("send"),1,av+20);if(ac>21)slider_anything(x,gensym("receive"),1,av+21);
        if(ac>22&&av[22].a_type==A_FLOAT)x->clip=atom_getfloat(av+22)!=0;circle_clip(x);ac=0;
    }
    if(ac&&av[0].a_type==A_FLOAT){
        x->width=fmaxf(12,atom_getfloatarg(0,ac,av));x->height=fmaxf(12,atom_getfloatarg(1,ac,av));
        for(int i=0;i<2;i++){x->lo[i]=atom_getfloatarg(2+i*2,ac,av);x->hi[i]=atom_getfloatarg(3+i*2,ac,av);}
        x->line=atom_getfloatarg(6,ac,av)!=0;x->grid=atom_getfloatarg(13,ac,av)!=0;x->jump=atom_getfloatarg(14,ac,av)!=0;x->init=atom_getfloatarg(15,ac,av)!=0;
        if(ac>=13){x->background=slider_color(3,av+7);x->foreground=slider_color(3,av+10);}
        for(int i=0;i<2;i++)x->value[i]=clip(x->init?atom_getfloatarg(16+i,ac,av):0,x->lo[i],x->hi[i]);
        if(ac>18)slider_anything(x,gensym("send"),1,av+18);if(ac>19)slider_anything(x,gensym("receive"),1,av+19);
    }else while(ac){
        const char*flag=atom_getsymbol(av)->s_name;if(*flag!='-'){pd_error(x,"slider2d: invalid creation argument");break;}
        if(!strcmp(flag,"-noclip")){x->clip=0;av++;ac--;continue;}
        if(!strcmp(flag,"-nogrid")){x->grid=0;av++;ac--;continue;}
        if(!strcmp(flag,"-savestate")){x->init=1;av++;ac--;continue;}
        int n=(!strcmp(flag,"-range")||!strcmp(flag,"-xrange")||!strcmp(flag,"-yrange")||!strcmp(flag,"-dim"))?2:(!strcmp(flag,"-bgcolor")||!strcmp(flag,"-fgcolor"))?3:1;
        if(!strcmp(flag,"-bgcolor1")||!strcmp(flag,"-bgcolor2"))n=3;
        if(n==3&&ac>1&&av[1].a_type==A_SYMBOL)n=1;
        if(ac<n+1){pd_error(x,"slider2d: incomplete %s",flag);break;}slider_anything(x,gensym(flag+1),n,av+1);av+=n+1;ac-=n+1;
    }
    outlet_new(&x->object,&s_list);x->clock=clock_new(x,(t_method)slider_load);clock_delay(x->clock,0);return x;
}
void gpui_else_slider2d_setup(void){
    slider_class=class_new(gensym("slider2d"),(t_newmethod)slider_new,(t_method)slider_free,sizeof(t_slider2d),CLASS_DEFAULT,A_GIMME,0);
    class_addcreator((t_newmethod)slider_new,gensym("else/slider2d"),A_GIMME,0);class_addbang(slider_class,slider_bang);class_addlist(slider_class,slider_list);class_addanything(slider_class,slider_anything);
    class_addmethod(slider_class,(t_method)slider_set,gensym("set"),A_GIMME,0);class_addmethod(slider_class,(t_method)slider_pointer,gensym("_gpui_pointer"),A_FLOAT,A_FLOAT,A_FLOAT,0);
    slider_widget.w_getrectfn=slider_rect;slider_widget.w_deletefn=slider_delete;slider_widget.w_displacefn=slider_displace;class_setwidget(slider_class,&slider_widget);
    circle_class=class_new(gensym("circle"),(t_newmethod)slider_new,(t_method)slider_free,sizeof(t_slider2d),CLASS_DEFAULT,A_GIMME,0);
    class_addcreator((t_newmethod)slider_new,gensym("else/circle"),A_GIMME,0);class_addbang(circle_class,slider_bang);class_addlist(circle_class,slider_list);class_addanything(circle_class,slider_anything);
    class_addmethod(circle_class,(t_method)slider_set,gensym("set"),A_GIMME,0);class_addmethod(circle_class,(t_method)slider_pointer,gensym("_gpui_pointer"),A_FLOAT,A_FLOAT,A_FLOAT,0);class_setwidget(circle_class,&slider_widget);
}
