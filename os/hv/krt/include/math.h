#pragma once
double sqrt(double); double floor(double); double ceil(double); double fabs(double);
double fmod(double, double); double trunc(double); double round(double);
float sqrtf(float); float floorf(float); float ceilf(float); float fabsf(float);
#define INFINITY __builtin_inff()
#define NAN __builtin_nanf("")
#define isnan(x) __builtin_isnan(x)
#define isinf(x) __builtin_isinf(x)
#define signbit(x) __builtin_signbit(x)
