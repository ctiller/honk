//! The declarations of exact.rs's operations for generated code
//! (runtime_ext.h).

pub const RUNTIME_EXACT_EXT: &str = r#####"
/* Spec code's exact numbers (runtime_impl.h): the handles' operations. */
GS_API uint64_t gs_x_i64(int64_t v);
GS_API uint64_t gs_x_u64(uint64_t v);
GS_API uint64_t gs_x_add(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_sub(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_mul(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_div(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_mod(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_neg(uint64_t x);
GS_API int64_t gs_x_cmp(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_and(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_or(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_xor(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_not(uint64_t x);
GS_API uint64_t gs_x_shl(uint64_t x, uint64_t n);
GS_API uint64_t gs_x_shr(uint64_t x, uint64_t n);
GS_API int64_t gs_x_fits(uint64_t x, int64_t code);
GS_API uint64_t gs_x_bits(uint64_t x);
GS_API uint64_t gs_x_to(uint64_t x, int64_t code);
GS_API uint64_t gs_x_nat(uint64_t x);
GS_API uint64_t gs_x_r_int(uint64_t x);
GS_API uint64_t gs_x_r_f64(double d);
GS_API uint64_t gs_x_radd(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_rsub(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_rmul(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_rdiv(uint64_t x, uint64_t y);
GS_API uint64_t gs_x_rneg(uint64_t x);
GS_API int64_t gs_x_rcmp(uint64_t x, uint64_t y);
GS_API double gs_x_f64(uint64_t x);
GS_API float gs_x_f32(uint64_t x);
GS_API uint64_t gs_x_lit_text(const uint8_t *p, int64_t len, int64_t real);
#ifndef GS_FREESTANDING /* (gcc -O0 keeps it; the freestanding runtime has no exact arithmetic) */
static GS_UNUSED uint64_t gs_x_lit(sl_u8 s, int64_t real) { return gs_x_lit_text(s.data, s.len, real); }
#endif
"#####;
