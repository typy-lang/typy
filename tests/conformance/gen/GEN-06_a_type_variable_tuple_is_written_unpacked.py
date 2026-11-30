# typy-test: GEN-06
# typy-expect: rejected E0408 at 4:24
# `Ts` stands for several types, so an annotation writes it unpacked, as `*Ts`.
def count[*Ts](values: Ts) -> int:
    return 1
