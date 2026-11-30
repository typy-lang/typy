# typy-test: GEN-06
# typy-expect: accepted
def pair[*Ts](*values: *Ts) -> tuple[*Ts]:
    return values


def forward[*Ts](*values: *Ts) -> tuple[*Ts]:
    return pair(*values)


def labelled[*Ts](label: str, *values: *Ts) -> tuple[str, *Ts]:
    return (label, *forward(*values))


print(forward(1, "a"), forward(), forward(2.5))
print(labelled("x", 1, [2], None))
