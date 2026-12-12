.global _start
_start:
 mov $1000000,%eax
.L:
 dec %eax
 jnz .L
 mov $60,%eax
 xor %edi,%edi
 syscall
