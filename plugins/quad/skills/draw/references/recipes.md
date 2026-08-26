# Recipes

Each is a whole file that compiles. Copy one, rename the boxes, and check the result with
`quadc build d.quad -f text -o d.txt && cat d.txt`.

## Contents

- [A linear pipeline](#a-linear-pipeline)
- [A question with two answers](#a-question-with-two-answers)
- [Keeping the main path straight](#keeping-the-main-path-straight)
- [A retry loop](#a-retry-loop)
- [A fork that meets again, symmetrically](#a-fork-that-meets-again-symmetrically)
- [Two parallel paths held apart](#two-parallel-paths-held-apart)
- [A fan-out, with the source as wide as what it serves](#a-fan-out-with-the-source-as-wide-as-what-it-serves)
- [Swimlanes](#swimlanes)
- [An aside that runs sideways](#an-aside-that-runs-sideways)
- [A band that reads backwards](#a-band-that-reads-backwards)
- [Marking the path that goes wrong](#marking-the-path-that-goes-wrong)
- [Marking something outside the system](#marking-something-outside-the-system)
- [Two arrows between one pair](#two-arrows-between-one-pair)
- [Boxes that line up without an arrow between them](#boxes-that-line-up-without-an-arrow-between-them)
- [A diagram running across the page](#a-diagram-running-across-the-page)
- [Telling two sorts of box apart](#telling-two-sorts-of-box-apart)

## A linear pipeline

The whole diagram can be a list of arrows: a name used in an arrow becomes a box.

```quad
diagram "Build" { flow down }

io  source "Source"
box compile "Compile"
box test "Run tests"
end publish "Publish"

source -> compile -> test -> publish
```

## A question with two answers

`choice` draws the diamond. Each answer is a word on its arrow. Keep a `choice` label short — a
diamond holds about half the words a rectangle does.

```quad
box    start "Start"
choice ok    "Valid?"
box    carry "Carry on"
end    stop  "Stop"

start -> ok
ok -> carry : yes
ok -> stop : no
```

## Keeping the main path straight

Name the whole happy path with `sameline` and it comes out as one straight line, with the other
answer moved out of its way. This is the statement that makes a diagram read as one thing with
branches.

```quad
box    start "Start"
choice ok    "Valid?"
box    carry "Carry on"
box    stop  "Stop"
end    done  "Done"

start -> ok
ok -> carry : yes
ok -> stop : no
carry -> done
stop -> done

sameline start ok carry done
order ok: carry stop
```

`order ok: carry stop` puts the answer you want read first on the left. Without it the successors
go in the order their arrows were written.

## A retry loop

An arrow from a box to itself leaves one side and comes back by another. An arrow to an earlier box
is drawn round the outside.

```quad
box    try  "Try"
choice ok   "OK?"
end    done "Done"

try -> ok
ok -> done : yes
ok -> try : no

try -> try : again
```

`side try left` turns the loop over, so it leaves and returns on the other side.

## A fork that meets again, symmetrically

`between` at both ends — over the box the branches leave and the box they meet at — is what makes
the picture come out even.

```quad
box ingest "Ingest"
box pa "Parse A"
box pb "Parse B"
end merge "Merge"

ingest -> pa -> merge
ingest -> pb -> merge

apart pa pb: 2 lines
between pa pb: ingest
between pa pb: merge
```

## Two parallel paths held apart

Each path on a line of its own, and a fixed number of lines between them.

```quad
io  ingest "Ingest"
box pa "Parse A"
box ea "Enrich A"
box sa "Score A"
box pb "Parse B"
box eb "Enrich B"
box sb "Score B"
end merge "Merge"

ingest -> pa -> ea -> sa -> merge
ingest -> pb -> eb -> sb -> merge

sameline pa ea sa
sameline pb eb sb
apart pa pb: 2 lines
between pa pb: ingest
between pa pb: merge
```

Delete `sameline pb eb sb` and the second chain bends around the first.

## A fan-out, with the source as wide as what it serves

`covers` stretches a box from the first line its named boxes occupy to the last. You never write
how many, so adding a fourth worker leaves the file correct.

```quad
diagram "Fan out" { flow down }

box broker "Message broker"
box wa "Worker A"
box wb "Worker B"
box wc "Worker C"

broker -> wa
broker -> wb
broker -> wc

covers broker: wa wb wc
```

Under `flow right` the same statement makes the broker tall rather than wide.

## Swimlanes

A band behind the boxes each owner is responsible for. Each box belongs to at most one lane, the
bands lie in declaration order, and each is as wide as its own members need.

```quad
diagram "Checkout" { flow down }

box place     "Place order"
box validate  "Validate order"
box authorize "Authorize card"
end confirm   "Confirm to buyer"

place -> validate -> authorize -> confirm

lane customer "Customer" { place confirm }
lane system   "System"   { validate }
lane bank     "Bank"     { authorize }
```

The path here is not straight, and cannot be. A lane is a band of lines and `sameline` puts boxes
on one line, so a path that hands over between lanes is one or the other. Handing over is the
picture a swimlane diagram is about, so keep `sameline` for a path that stays inside one lane:

```quad
diagram "Request through a CDN" { flow down }

end    browser  "Browser"
io     request  "GET /page"
box    edge_node "Edge node"
choice cached   "In cache?"
box    origin   "Origin"
box    render   "Render page"
box    fill     "Fill cache"
io     response "Response"

browser -> request -> edge_node -> cached
cached -> response : hit
cached -> origin : miss
origin -> render -> fill -> response

sameline request edge_node cached response
order cached: response origin
apart cached fill: 1 lines

role external { origin, render }

lane client "Client"   { browser }
lane cdn    "CDN edge" { request edge_node cached fill response }
lane back   "Origin"   { origin render }
```

`apart cached fill: 1 lines` is what takes `Fill cache` off the straight path so the `hit` arrow
runs down it clean. Without that line it lands on the path and the arrow bows around it — a picture
that compiles and reads wrong, which is what the text backend is for catching.

## An aside that runs sideways

A group is placed as one thing, and a `flow` inside it turns its members without turning the
diagram. An arrow may name the group itself, and then it is about the whole region.

```quad
diagram "Checkout" { flow down }

box charge "Charge card"
box log    "Log failure"
box notify "Notify buyer"
box hold   "Hold order"

log -> notify -> hold
charge -> recovery : declined

group recovery "Recovery" { flow right; log notify hold }
```

## A band that reads backwards

A lane has no direction of its own. To make one read the other way, put a group inside it carrying
its own `flow`.

```quad
box submit "Submit"
box check  "Check"
box pay    "Pay"
box refund "Refund"
box cancel "Cancel"
box closed "Closed"

submit -> check -> pay
refund -> cancel -> closed

group unwind "Unwinding" { flow up; refund cancel closed }

lane forward  "Forward"  { submit check pay }
lane backward "Back out" { unwind }
```

## Marking the path that goes wrong

`role` marks what a thing is; the theme decides what that looks like. One statement covers the box
and the arrow into it.

```quad
choice valid  "Valid?"
box    charge "Charge card"
box    reject "Reject order"

valid -> charge : yes
valid -> reject : no

role error { reject, valid -> reject }
```

`error`, `external` and `muted` are the three names the built-in theme knows.

## Marking something outside the system

A service someone else runs, or a step done by hand.

```quad
box  build   "Build"
box  sign    "Sign artifacts"
box  notary  "Notarize"
end  ship    "Publish"

build -> sign -> notary -> ship

role external { notary }
```

## Two arrows between one pair

They stay two arrows, each with its own place on the side of the box and its own label.

```quad
box parse "Parse"
end store "Store"

parse -> store
parse -> store : again
```

## Boxes that line up without an arrow between them

`sameline` claims nothing about arrows.

```quad
box  receive   "Receive"
box  transform "Transform"
box  publish   "Publish"
note audit     "Audit log"
note metrics   "Metrics sink"

receive -> transform -> publish
receive -> audit
publish -> metrics

sameline audit metrics
```

## A diagram running across the page

One word, and every other statement in the file still means what it said.

```quad
diagram "Pipeline" { flow right }

io  seed  "Seed URL"
box fetch "Fetch page"
box parse "Parse"
end store "Store"

seed -> fetch -> parse -> store
```

## Telling two sorts of box apart

With no `kind` anywhere, every box in a diagram is one size. Declare a kind where two sorts should
be comparable within themselves and distinguishable from each other. Each kind settles on its own
width, so widening one leaves the other where it was.

```quad
kind stage box    spans [1, 2]
kind gate  choice spans [1, 2]

stage build "Build"
stage test  "Run the whole test suite"
gate  ok    "All green?"

build -> test -> ok
```
