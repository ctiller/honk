Handler members restating parameter and result types

Run with an existing compiler:
  python3 honkc/tc/testdata/restated_types/run.py --honkc /absolute/path/to/honkc --out /new/output/directory

A handler member may restate its member's parameter and result types, and
what it writes must match the capability's exactly (effects §3.1), compared
as resolved types. The programs are honki's
honki/tests/effects/handler_member_restated_*.honk without their headers:
the rejects restate i32 for i64, the accepted programs restate the same types
or leave them out.

Two more: an alias and a generic capability's instance resolve to the
member's type and are accepted, and a parameter of that instance restated
as another type is rejected.
