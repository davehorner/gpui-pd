/* MIT; independent compatibility API for the selected oscillators. */
#include <stdint.h>
#include "m_imp.h"
int magic_inlet_connection(t_object *,t_glist *,int,t_symbol *);
void magic_setnan(t_float *);
int magic_isnan(t_float);

#define else_magic_inlet_connection magic_inlet_connection
#define else_magic_setnan magic_setnan
#define else_magic_isnan magic_isnan
