/* MIT: declarations bridging the selected 2022 ELSE GUI API to pinned Pd. */
#include "m_pd.h"
#include "g_canvas.h"
t_rtext *glist_findrtext(t_glist *,t_text *);
int rtext_width(t_rtext *);
int rtext_height(t_rtext *);
/* Tcl/Tk is not part of the embedded host. Native widgets render separately. */
#define sys_gui(...) ((void)0)
#define sys_vgui(...) ((void)0)
