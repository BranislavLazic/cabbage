; Branch example - demonstrates conditional execution
; Shows if-else style branching with JUMPIFZERO

; Example 1: Value is zero - takes the jump
    ICONST 0
    JUMPIFZERO is_zero
    LOADCONST "This won't print"
    PRINT
    JUMP end1
is_zero:
    LOADCONST "Value was zero!"
    PRINT
end1:

; Example 2: Value is non-zero - doesn't take the jump
    ICONST 42
    JUMPIFZERO skip
    LOADCONST "Value was non-zero!"
    PRINT
    JUMP end2
skip:
    LOADCONST "This won't print"
    PRINT
end2:

; Example 3: Unconditional jump skips code
    JUMP final
    LOADCONST "Skipped by JUMP"
    PRINT
final:
    LOADCONST "Done!"
    PRINT
    HALT
