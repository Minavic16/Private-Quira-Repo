import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';

/// Dark, immersive surface used for the two moments that deserve focus:
/// the learner's current setup and their evidence of progress.
class QuiraHero extends StatelessWidget {
  const QuiraHero({
    required this.child,
    super.key,
    this.padding = const EdgeInsets.all(QuiraSpacing.lg),
  });

  final Widget child;
  final EdgeInsetsGeometry padding;

  @override
  Widget build(BuildContext context) {
    return Container(
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: QuiraColors.night,
        borderRadius: QuiraRadius.hero,
        boxShadow: QuiraElevation.card,
      ),
      child: Stack(
        children: [
          const Positioned.fill(
            child:
                IgnorePointer(child: CustomPaint(painter: _HeroOrbitPainter())),
          ),
          Padding(padding: padding, child: child),
        ],
      ),
    );
  }
}

class _HeroOrbitPainter extends CustomPainter {
  const _HeroOrbitPainter();

  @override
  void paint(Canvas canvas, Size size) {
    final centre = Offset(size.width * 0.92, size.height * 0.14);
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1;

    for (var index = 0; index < 4; index += 1) {
      final radius = 58.0 + (index * 52);
      paint.color = QuiraColors.onNight.withValues(alpha: 0.07 - index * 0.01);
      canvas.drawCircle(centre, radius, paint);
    }

    final dot = Paint()..style = PaintingStyle.fill;
    dot.color = QuiraColors.nightAccent.withValues(alpha: 0.55);
    canvas.drawCircle(
      Offset(size.width * 0.86, size.height * 0.38),
      4.5,
      dot,
    );

    dot.color = QuiraColors.onNight.withValues(alpha: 0.16);
    canvas.drawCircle(
      Offset(size.width * 0.76, size.height * 0.72),
      2.5,
      dot,
    );

    final arc = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.2
      ..strokeCap = StrokeCap.round
      ..color = QuiraColors.nightAccent.withValues(alpha: 0.24);
    canvas.drawArc(
      Rect.fromCircle(
          center: Offset(size.width * 0.08, size.height * 0.9), radius: 74),
      -math.pi * 0.75,
      math.pi * 0.7,
      false,
      arc,
    );
  }

  @override
  bool shouldRepaint(_HeroOrbitPainter oldDelegate) => false;
}
