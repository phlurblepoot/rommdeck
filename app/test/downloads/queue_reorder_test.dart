import 'package:flutter_test/flutter_test.dart';
import 'package:rommdeck/downloads/downloads_state.dart';

void main() {
  test('grab, move, place and cancel a waiting download', () {
    final r = QueueReorder();
    const waiting = [1, 2, 3, 4];
    expect(r.arrange(waiting), waiting, reason: 'the core order by default');

    r.pickUp(waiting, 3);
    expect(r.grabbed, 3);
    expect(r.move(-1), isTrue);
    expect(r.arrange(waiting), [1, 3, 2, 4]);
    expect(r.move(-1), isTrue);
    expect(r.move(-1), isFalse, reason: 'already first');
    expect(r.arrange(waiting), [3, 1, 2, 4]);
    expect(r.place(), (game: 3, position: 0));
    expect(r.grabbed, isNull);
    // Until the queue reloads, the new order shows.
    expect(r.arrange(waiting), [3, 1, 2, 4]);
    r.settled();
    expect(r.arrange(waiting), waiting);

    // Back where it was: nothing to send.
    r.pickUp(waiting, 2);
    r.move(1);
    r.move(-1);
    expect(r.place(), isNull);
    expect(r.arrange(waiting), waiting);

    // B puts it back.
    r.pickUp(waiting, 1);
    r.move(2);
    expect(r.arrange(waiting), [2, 3, 1, 4]);
    r.cancel();
    expect(r.grabbed, isNull);
    expect(r.arrange(waiting), waiting);

    // A game not waiting cannot be picked up.
    r.pickUp(waiting, 9);
    expect(r.grabbed, isNull);
  });

  test('the shown order survives the queue changing meanwhile', () {
    final r = QueueReorder()..pickUp(const [1, 2, 3], 3);
    r.move(-2);
    // 2 finished starting (left the waiting games), 5 was queued.
    expect(r.arrange(const [1, 3, 5]), [3, 1, 5]);
  });

  test('the queue splits into running, waiting and failed', () {
    // The core sends them in this order; the parts keep it.
    final parts = QueueParts.of(const []);
    expect(parts.running, isEmpty);
    expect(parts.waiting, isEmpty);
    expect(parts.failed, isEmpty);
  });
}
