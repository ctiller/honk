# honki and a variant array literal's order

honki rejects `[Shape.Circle { r: 1 }, Shape.Dot]` (expects
`Shape.Circle`) yet accepts the reverse order (language §8.2).
