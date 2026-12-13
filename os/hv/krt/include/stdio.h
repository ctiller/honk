#pragma once
#include <stddef.h>
#include <stdarg.h>
typedef struct hv_file FILE;
extern FILE *stdout, *stderr;
int snprintf(char *, size_t, const char *, ...);
