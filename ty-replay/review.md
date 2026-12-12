# Review of the import scheduling rule

The code runs only for an initial full check with multiple workers and a
project larger than the worker count but containing at most 64 files.
The worker count is therefore between 2 and 63. The existing largest file
stays in front. The next at most 4W−1 file handles are permuted with a
stable sort. Ties keep their size ordering and the queue after this
window is unchanged. No handle is dropped or introduced. The key uses
cached ordinary source text when available and calls the normal cancellation
check. It skips notebooks. The key does not change or invoke module
resolution. The project may shadow the bundled stubs. Multiline strings
can contain false positives, and indenting or aliasing imports differently
can change the hint. None of those cases changes what is checked.

The revised version bounds scanning at a UTF-8 boundary in the first 16 KiB
and considers at most 128 lines per file. The earlier limit on line count
alone could still scan a full generated file. Looking up module names in
the bundled zip and creating paths incur extra work. Reducing idle worker
time can help wall time even if the CPU time increases.

I compared upstream scheduling changes including #30941, #30985, #31109,
#31114, #31303, #31304 and #31329. In particular #31109 resolves inbound
imports across files. In ruff-dev #96 schedules extra indexing work on
a fixed set of bundled stubs. #99 spreads peers across different outgoing
names if overlap is high. #104 counts module-level bindings and #106
counts await occurrences. They have different rankings. Of PR refs in
charliermarsh/ruff-dev that touched ty_project/src/lib.rs, none ranked
files this way. Searches included closed and draft work. The queue
changes in #99, #104 and #106 interact with this patch. Treat all as
alternative policies pending a separate combined benchmark.
