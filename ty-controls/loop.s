.global _start
_start:
 mov $10000,%ecx
.Lnext:
 dec %ecx
 jnz .Lnext
 mov $60,%eax
 xor %edi,%edi
 syscall
