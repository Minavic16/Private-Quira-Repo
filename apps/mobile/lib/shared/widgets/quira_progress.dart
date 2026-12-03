import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../core/design/quira_tokens.dart';

class QuiraProgressBar extends StatelessWidget {
  const QuiraProgressBar({
    required this.value,
    super.key,
    this.height = 8,
    this.color = QuiraColors.accent,
    this.trackColor = QuiraColors.accentSoft,
  });

  final double value;
  final double height;
  final Color color;
  final Color trackColor;

  @override
  Widget build(BuildContext context) {
    final target = value.clamp(0.0, 1.0);

    return ClipRRect(
      borderRadius: BorderRadius.circular(height),
      child: SizedBox(
        height: height,
        child: Stack(
          fit: StackFit.expand,
          children: [
            ColoredBox(color: trackColor),
            TweenAnimationBuilder<double>(
              tween: Tween<double>(begin: 0, end: target),
              duration: QuiraMotion.scaled(context, QuiraMotion.emphasized),
              curve: QuiraMotion.enter,
              builder: (context, animated, child) {
                return Align(
                  alignment: Alignment.centerLeft,
                  child: FractionallySizedBox(
                    widthFactor: animated,
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        color: color,
                        borderRadius: BorderRadius.circular(height),
                      ),
                    ),
                  ),
                );
              },
            ),
          ],
        ),
      ),
    );
  }
}

/// A segmented ring used for immersive progress moments.
///
/// With a value of zero every segment stays in the track colour, which is the
/// honest "no evidence yet" state rather than an empty decorative dial.
class QuiraSegmentedRing extends StatelessWidget {
  const QuiraSegmentedRing({
    required this.value,
    super.key,
    this.size = 148,
    this.stroke = 8,
    this.segments = 40,
    this.color = QuiraColors.nightAccent,
    this.trackColor = QuiraColors.nightLine,
    this.railColor,
    this.child,
  });

  final double value;
  final double size;
  final double stroke;
  final int segments;
  final Color color;
  final Color trackColor;

  /// Optional continuous rail painted behind the dots.
  final Color? railColor;
  final Widget? child;

  @override
  Widget build(BuildContext context) {
    final target = value.clamp(0.0, 1.0);

    return Semantics(
      label: '${(target * 100).round()} percent',
      child: SizedBox(
        width: size,
        height: size,
        child: TweenAnimationBuilder<double>(
          tween: Tween<double>(begin: 0, end: target),
          duration: QuiraMotion.scaled(context, QuiraMotion.gentle),
          curve: QuiraMotion.enter,
          builder: (context, animated, _) {
            return CustomPaint(
              painter: _SegmentedRingPainter(
                value: animated,
                stroke: stroke,
                segments: segments,
                color: color,
                trackColor: trackColor,
                railColor: railColor,
              ),
              child: Center(child: child),
            );
          },
        ),
      ),
    );
  }
}

class _SegmentedRingPainter extends CustomPainter {
  const _SegmentedRingPainter({
    required this.value,
    required this.stroke,
    required this.segments,
    required this.color,
    required this.trackColor,
    required this.railColor,
  });

  final double value;
  final double stroke;
  final int segments;
  final Color color;
  final Color trackColor;
  final Color? railColor;

  @override
  void paint(Canvas canvas, Size size) {
    final centre = size.center(Offset.zero);
    final radius = (size.shortestSide - stroke) / 2;
    final step = (math.pi * 2) / segments;
    final lit = (segments * value).round();

    final rail = railColor;
    if (rail != null) {
      canvas.drawCircle(
        centre,
        radius,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = stroke * 0.55
          ..color = rail,
      );
    }

    final dot = Paint()..style = PaintingStyle.fill;
    for (var index = 0; index < segments; index += 1) {
      dot.color = index < lit ? color : trackColor;
      final angle = -math.pi / 2 + (index * step);
      canvas.drawCircle(
        Offset(
          centre.dx + math.cos(angle) * radius,
          centre.dy + math.sin(angle) * radius,
        ),
        stroke / 2,
        dot,
      );
    }
  }

  @override
  bool shouldRepaint(_SegmentedRingPainter oldDelegate) {
    return oldDelegate.value != value ||
        oldDelegate.stroke != stroke ||
        oldDelegate.segments != segments ||
        oldDelegate.color != color ||
        oldDelegate.trackColor != trackColor ||
        oldDelegate.railColor != railColor;
  }
}

class QuiraProgressRing extends StatelessWidget {
  const QuiraProgressRing({
    required this.value,
    super.key,
    this.size = 64,
    this.stroke = 6,
    this.color = QuiraColors.accent,
    this.trackColor = QuiraColors.accentSoft,
    this.child,
  });

  final double value;
  final double size;
  final double stroke;
  final Color color;
  final Color trackColor;
  final Widget? child;

  @override
  Widget build(BuildContext context) {
    final target = value.clamp(0.0, 1.0);

    return SizedBox(
      width: size,
      height: size,
      child: TweenAnimationBuilder<double>(
        tween: Tween<double>(begin: 0, end: target),
        duration: QuiraMotion.scaled(context, QuiraMotion.emphasized),
        curve: QuiraMotion.enter,
        builder: (context, animated, _) {
          return CustomPaint(
            painter: _ProgressRingPainter(
              value: animated,
              stroke: stroke,
              color: color,
              trackColor: trackColor,
            ),
            child: Center(child: child),
          );
        },
      ),
    );
  }
}

class _ProgressRingPainter extends CustomPainter {
  const _ProgressRingPainter({
    required this.value,
    required this.stroke,
    required this.color,
    required this.trackColor,
  });

  final double value;
  final double stroke;
  final Color color;
  final Color trackColor;

  @override
  void paint(Canvas canvas, Size size) {
    final centre = size.center(Offset.zero);
    final radius = (size.shortestSide - stroke) / 2;
    final rect = Rect.fromCircle(center: centre, radius: radius);
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = stroke
      ..strokeCap = StrokeCap.round;

    paint.color = trackColor;
    canvas.drawCircle(centre, radius, paint);

    if (value > 0) {
      paint.color = color;
      canvas.drawArc(rect, -math.pi / 2, math.pi * 2 * value, false, paint);
    }
  }

  @override
  bool shouldRepaint(_ProgressRingPainter oldDelegate) {
    return oldDelegate.value != value ||
        oldDelegate.stroke != stroke ||
        oldDelegate.color != color ||
        oldDelegate.trackColor != trackColor;
  }
}
