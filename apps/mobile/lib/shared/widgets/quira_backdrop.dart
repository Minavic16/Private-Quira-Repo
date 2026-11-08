import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';

/// The warm mesh gradient behind every Quira surface.
///
/// The colours and anchor points mirror the approved reference: cream at the
/// top-left, marigold at the top-right, mauve down the left edge, and a cool
/// blue at the bottom-right. The base is the same paper tone as
/// [QuiraColors.canvas], so text contrast and solid fallbacks remain intact.
class QuiraBackdrop extends StatelessWidget {
  const QuiraBackdrop({required this.child, super.key});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    final highContrast = MediaQuery.maybeOf(context)?.highContrast ?? false;

    return Stack(
      fit: StackFit.expand,
      children: [
        Positioned.fill(
          child: RepaintBoundary(
            child: highContrast
                ? const ColoredBox(color: QuiraColors.canvas)
                : const CustomPaint(painter: _QuiraBackdropPainter()),
          ),
        ),
        child,
      ],
    );
  }
}

class _QuiraBackdropPainter extends CustomPainter {
  const _QuiraBackdropPainter();

  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(
      Offset.zero & size,
      Paint()..color = QuiraColors.canvas,
    );

    // Radius and anchors follow the shortest side so the composition keeps
    // its proportions from a 320px phone up to a wide desktop window.
    final scale = size.shortestSide.clamp(360.0, 980.0);

    _paintGlow(
      canvas,
      center: Offset(size.width * 1.03, -size.height * 0.04),
      radius: scale * 0.95,
      color: QuiraColors.accent,
      opacity: 0.80,
      stops: const [0, 0.35, 0.85, 1],
      alphaFactors: const [1, 1, 0.2, 0],
    );

    _paintGlow(
      canvas,
      center: Offset(-size.width * 0.04, size.height * 0.485),
      radius: scale * 0.56,
      color: const Color(0xFFAD7CA4),
      opacity: 0.60,
      stops: const [0, 0.30, 1],
      alphaFactors: const [1, 0.86, 0],
    );

    _paintGlow(
      canvas,
      center: Offset(size.width * 1.02, size.height * 0.88),
      radius: scale * 0.55,
      color: const Color(0xFF6F94C0),
      opacity: 0.52,
      stops: const [0, 0.25, 1],
      alphaFactors: const [1, 0.86, 0],
    );

    _paintGlow(
      canvas,
      center: Offset(-size.width * 0.05, size.height * 1.0),
      radius: scale * 0.50,
      color: const Color(0xFFE7A18A),
      opacity: 0.08,
      stops: const [0, 0.30, 1],
      alphaFactors: const [1, 0.80, 0],
    );
  }

  void _paintGlow(
    Canvas canvas, {
    required Offset center,
    required double radius,
    required Color color,
    required double opacity,
    required List<double> stops,
    required List<double> alphaFactors,
  }) {
    final colors = [
      for (final factor in alphaFactors)
        color.withValues(alpha: opacity * factor),
    ];
    final shader = RadialGradient(
      colors: colors,
      stops: stops,
    ).createShader(Rect.fromCircle(center: Offset.zero, radius: radius));

    canvas.save();
    canvas.translate(center.dx, center.dy);
    canvas.drawCircle(
      Offset.zero,
      radius,
      Paint()..shader = shader,
    );
    canvas.restore();
  }

  @override
  bool shouldRepaint(_QuiraBackdropPainter oldDelegate) => false;
}
