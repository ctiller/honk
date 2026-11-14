# honki places a capability member's ensures at the clause, not the resume

Targets §5.2 records a capability member's `ensures`, checked at every
`resume` of it, at the `resume`, but `honki` records it, and reports its
hole, at the clause's `ensures` token: `honki call` lists
`obligation ensures 3:31 false` at the capability's declaration. Fix:
record it at the `resume` being checked.
