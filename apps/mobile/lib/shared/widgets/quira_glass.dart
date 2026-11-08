import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';

enum QuiraGlassTone { dark, light }

/// The five approved glass moments use this widget: the Home Continue card,
/// the featured subject card, the Progress card, the selected exam card and
/// the floating mobile tab bar. Nothing else should use a backdrop blur.
///
/// Flutter has no CSS `@supports (backdrop-filter)` query and no
/// `prefers-reduced-transparency` flag, so high-contrast mode (and an explicit
/// [forceSolid] switch for tests) falls back to the opaque surfaces.
class QuiraGlass extends StatefulWidget {
  const QuiraGlass({
    required this.child,
    super.key,
    this.tone = QuiraGlassTone.dark,
    this.padding = const EdgeInsets.all(QuiraSpacing.lg),
    this.radius = QuiraRadius.lg,
    this.blur = 26,
    this.specular = true,
    this.forceSolid = false,
  });

  final Widget child;
  final QuiraGlassTone tone;
  final EdgeInsetsGeometry padding;
  final double radius;
  final double blur;
  final bool specular;
  final bool forceSolid;

  @override
  State<QuiraGlass> createState() => _QuiraGlassState();
}

class _QuiraGlassState extends State<QuiraGlass> {
  final ValueNotifier<Alignment> _specular =
      ValueNotifier(const Alignment(-0.55, -0.85));

  @override
  void dispose() {
    _specular.dispose();
    super.dispose();
  }

  void _handleHover(PointerHoverEvent event) {
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.hasSize) return;
    final local = box.globalToLocal(event.position);
    final x = (local.dx / box.size.width).clamp(0.0, 1.0);
    final y = (local.dy / box.size.height).clamp(0.0, 1.0);
    _specular.value = Alignment(x * 2 - 1, y * 2 - 1);
  }

  @override
  Widget build(BuildContext context) {
    final dark = widget.tone == QuiraGlassTone.dark;
    final highContrast = MediaQuery.maybeOf(context)?.highContrast ?? false;
    final solid = widget.forceSolid || highContrast;
    final radius = BorderRadius.circular(widget.radius);

    final base = dark ? const Color(0xAD5A5248) : const Color(0xE6FFFCF7);
    final sheen = LinearGradient(
      begin: Alignment.topLeft,
      end: Alignment.bottomRight,
      colors: dark
          ? [
              Colors.white.withValues(alpha: 0.16),
              Colors.white.withValues(alpha: 0.03),
            ]
          : [
              Colors.white.withValues(alpha: 0.46),
              Colors.white.withValues(alpha: 0.08),
            ],
    );
    final borderColor = dark
        ? Colors.white.withValues(alpha: 0.32)
        : Colors.white.withValues(alpha: 0.85);

    return MouseRegion(
      onHover: widget.specular ? _handleHover : null,
      child: Container(
        decoration: BoxDecoration(
          borderRadius: radius,
          boxShadow: [
            BoxShadow(
              color: Colors.black.withValues(alpha: 0.10),
              blurRadius: 22,
              offset: const Offset(0, 10),
            ),
            BoxShadow(
              color: Colors.black.withValues(alpha: 0.05),
              blurRadius: 4,
              offset: const Offset(0, 1),
            ),
          ],
        ),
        child: ClipRRect(
          borderRadius: radius,
          child: Stack(
            children: [
              if (!solid)
                Positioned.fill(
                  child: BackdropFilter(
                    filter: ui.ImageFilter.compose(
                      outer: const ColorFilter.matrix(_glassMatrix),
                      inner: ui.ImageFilter.blur(
                        sigmaX: widget.blur,
                        sigmaY: widget.blur,
                      ),
                    ),
                    child: ColoredBox(color: base),
                  ),
                )
              else
                Positioned.fill(
                  child: ColoredBox(
                    color: dark ? QuiraColors.brownDeep : QuiraColors.surface,
                  ),
                ),
              Positioned.fill(
                child: DecoratedBox(
                  decoration: BoxDecoration(gradient: sheen),
                ),
              ),
              if (widget.specular && !solid)
                Positioned.fill(
                  child: IgnorePointer(
                    child: ValueListenableBuilder<Alignment>(
                      valueListenable: _specular,
                      builder: (context, alignment, _) {
                        return DecoratedBox(
                          decoration: BoxDecoration(
                            gradient: RadialGradient(
                              center: alignment,
                              radius: 0.9,
                              colors: [
                                Colors.white.withValues(
                                  alpha: dark ? 0.12 : 0.30,
                                ),
                                Colors.white.withValues(alpha: 0),
                              ],
                              stops: const [0, 1],
                            ),
                          ),
                        );
                      },
                    ),
                  ),
                ),
              Padding(padding: widget.padding, child: widget.child),
              Positioned.fill(
                child: IgnorePointer(
                  child: CustomPaint(
                    painter: _GlassEdgePainter(
                      borderColor: borderColor,
                      radius: widget.radius,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Saturation 200% then brightness 1.06, matching the approved glass spec.
const List<double> _glassMatrix = <double>[
  1.8946,
  -0.7581,
  -0.0765,
  0,
  0,
  -0.2254,
  1.3619,
  -0.0765,
  0,
  0,
  -0.2254,
  -0.7581,
  2.0435,
  0,
  0,
  0,
  0,
  0,
  1,
  0,
];

class _GlassEdgePainter extends CustomPainter {
  const _GlassEdgePainter({
    required this.borderColor,
    required this.radius,
  });

  final Color borderColor;
  final double radius;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final rrect = RRect.fromRectAndRadius(
      rect.deflate(0.5),
      Radius.circular(radius),
    );

    canvas.drawRRect(
      rrect,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1
        ..color = borderColor,
    );

    final top = Paint()
      ..color = Colors.white.withValues(alpha: 0.60)
      ..strokeWidth = 1;
    canvas.drawLine(
      Offset(radius, 1),
      Offset(size.width - radius, 1),
      top,
    );

    final bottom = Paint()
      ..color = Colors.white.withValues(alpha: 0.14)
      ..strokeWidth = 1;
    canvas.drawLine(
      Offset(radius, size.height - 1),
      Offset(size.width - radius, size.height - 1),
      bottom,
    );

    final inner = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2
      ..color = Colors.white.withValues(alpha: 0.10)
      ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 4);
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        rect.deflate(2),
        Radius.circular(math.max(0, radius - 2)),
      ),
      inner,
    );
  }

  @override
  bool shouldRepaint(_GlassEdgePainter oldDelegate) {
    return oldDelegate.borderColor != borderColor ||
        oldDelegate.radius != radius;
  }
}

/// Low-opacity marigold, plum, blue and coral light pools behind the app.
/// They give the approved glass surfaces something real to refract.
class QuiraAmbientGlow extends StatelessWidget {
  const QuiraAmbientGlow({super.key});

  @override
  Widget build(BuildContext context) {
    return IgnorePointer(
      child: RepaintBoundary(
        child: LayoutBuilder(
          builder: (context, constraints) {
            final scale = constraints.maxWidth.clamp(390.0, 1440.0);
            return Stack(
              children: [
                Positioned(
                  top: -scale * 0.35,
                  right: -scale * 0.28,
                  child: _Glow(
                    color: QuiraColors.accent,
                    size: scale * 0.62,
                    opacity: 0.18,
                  ),
                ),
                Positioned(
                  top: scale * 0.28,
                  left: -scale * 0.38,
                  child: _Glow(
                    color: const Color(0xFFD9577F),
                    size: scale * 0.52,
                    opacity: 0.10,
                  ),
                ),
                Positioned(
                  bottom: -scale * 0.38,
                  right: -scale * 0.32,
                  child: _Glow(
                    color: const Color(0xFF3F73B5),
                    size: scale * 0.58,
                    opacity: 0.12,
                  ),
                ),
                Positioned(
                  bottom: -scale * 0.30,
                  left: -scale * 0.34,
                  child: _Glow(
                    color: const Color(0xFFF26B3A),
                    size: scale * 0.50,
                    opacity: 0.10,
                  ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}

class _Glow extends StatelessWidget {
  const _Glow({
    required this.color,
    required this.size,
    required this.opacity,
  });

  final Color color;
  final double size;
  final double opacity;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        gradient: RadialGradient(
          colors: [
            color.withValues(alpha: opacity),
            color.withValues(alpha: 0),
          ],
          stops: const [0, 1],
        ),
      ),
    );
  }
}
