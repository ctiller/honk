# Whether std::n reaches a program's namespace n

Language §11.1 says the library's "`namespace n` is `std::n`" but not
whether a program's declarations in a namespace the library shares (a file
with `namespace ascii;` declaring `fn shout()`) are reachable as
`std::ascii::shout`; "Files may share a namespace" reads yes, "its global
declarations … are std's" reads no. Both compilers reject it, and no case
pins it. Fix: "its declarations in namespace n are `std::n`'s", with a case.
