Handler members restating their member's generics

Run with an existing compiler:
  python3 honkc/le/testdata/member_restatements/run.py --honkc /absolute/path/to/honkc --out /new/output/directory

A handler member may restate its member's generics, and what it writes must
match the capability's exactly (effects §3.1). The rejects restate a generic
under another name and restate one more than the member has; the accepted
program restates the generic as written and calls it by that name.

The restatement also keeps each generic's kind (braced or plain) and its
bound, its row included; the rejects for those say which differs.

Rows are compared as sets: a group stands for its members, Check and Abort
are always there, and a capability written twice is one
(docs/findings/row-duplicate-capability.md); the two bound oks cover groups
and a duplicate, each in both directions.
