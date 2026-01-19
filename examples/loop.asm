; Loop example - countdown from 5 to 0
; Demonstrates DUP, JUMP, and JUMPIFZERO

    ICONST 5            ; counter = 5

loop:
    DUP                 ; duplicate counter for printing
    PRINT               ; print current value (consumes one copy)
    ICONST -1
    IADD                ; counter = counter + (-1)
    DUP                 ; duplicate for zero check
    JUMPIFZERO done     ; exit if counter is 0
    JUMP loop           ; continue looping

done:
    LOADCONST "Done!"
    PRINT
    HALT
