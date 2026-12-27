# Automatic brightness

Remya Core adjusts hardware brightness independently for each supported,
connected display. The global switch is off by default. If no source is
selected, Core prefers an available ambient light sensor, then the daylight
estimate. A selected source that becomes unavailable reports its error. A
camera is used only when explicitly selected and automatic brightness is enabled.

## Light sources

- **Sensor:** iio-sensor-proxy supplies ambient light readings over the system
  D-Bus. Readings in lux are used directly. Vendor units are mapped
  logarithmically from 0–100 to 0–837 equivalent lux. The sensor is claimed
  while it is the active automatic brightness source and released on disable or
  source change. An IIO light sensor requires iio-sensor-proxy.
- **Daylight:** the solar elevation is calculated from the system time and the
  representative location of its time zone. It is evaluated every five minutes.
  Equivalent indoor illuminance is estimated from elevation, with values of
  5 lux at −6°, 40 at 0°, 150 at 10°, 400 at 30° and 800 at 60° and above.
  Weather, indoor lighting and the user's exact location are unknown.
- **Camera:** a compatible V4L2 camera must offer YUYV streaming and manual
  exposure control. A brief measurement takes frames at two exposure times
  with fixed gain. The difference in mean luminance divided by the exposure
  difference estimates the light while cancelling an additive image offset.
  Exposure times are reduced if the longer exposure saturates. This is an
  uncalibrated equivalent lux estimate. Camera measurements are scheduled
  every 1 to 120 minutes (default 5), and immediately on enable, source
  change and resumption. Core first looks at the image under the camera's
  automatic exposure: a visible scene that stays dark means a dark room (0 lux)
  and skips the fixed exposures. A visible scene the fixed exposures cannot
  measure is also 0 lux. A busy or covered camera leaves the previous
  level unchanged and reports an error until the next successful reading. A
  camera that reports a closed privacy switch while idle is not started. Others
  reveal it only while streaming, so scheduled measurements stop after a covered
  one until a pause ends or automatic brightness is enabled again.

## Brightness and manual adjustment

The curve interpolates in log(1 + lux), with these default brightness knots.

| Equivalent lux | 1 | 5 | 16 | 39 | 134 | 245 | 403 | 837 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Brightness (%) | 10 | 17 | 25 | 40 | 55 | 70 | 85 | 100 |

The first reading anchors a separate monotonic curve for each display
description and light source to the current hardware brightness. A first
reading below 1 lux uses the default curve instead, so a dark room dims at once. Outputs
sharing a description include the connector name in their identity. Sensor
changes below a roughly 20 percent step are ignored. Larger rises wait two
seconds and falls five seconds before acceptance. Camera changes require a
larger logarithmic step and confirmation by a second reading. Daylight changes
are accepted when the change exceeds the same light step used by the sensor.

Backlight changes ramp up at up to 50 percentage points per second and ramp
down at 10. DDC/CI monitors need a change of at least 10 percentage points and
wait at least 60 seconds between automatic writes. Hardware writes obey the
existing safe brightness floor. Energy saver dimming multiplies the current base
brightness by 0.7 on internal backlights.

A manual brightness change holds the brightness until the ambient light changes
substantially. A hold started in a fullscreen window ends when fullscreen ends.
A manual gamma adjustment also holds the hardware brightness and its gamma
is restored when the hold ends. A stable manual brightness preference held for
ten minutes with the display on can teach the curve. Fullscreen, gamma and
Energy saver dimming adjustments do not teach it. Learning adopts half the
difference at a time using a Gaussian-weighted local adjustment in log lux
with bounds on the change and monotonicity. Reset learned brightness starts
again with the current brightness.

An output can opt out individually. Disconnected outputs, displays without a
working brightness backend, disabled outputs and mirrors are excluded from
automatic writes. DDC/CI needs ddcutil and I2C access. Brightness observations
include an `automatic` flag identifying values matching the most recent
automatic write.

## Pausing and camera privacy

Sensor and camera sources pause with the lid closed. All sources pause while
screens are off or during sleep. Sensor claims are retained while paused,
but readings are discarded. A camera sample is taken immediately when the
pause ends, the sensor is read again, or the daylight estimate is reevaluated,
according to the selected source.

Camera frames stay in memory and are reduced to one number. Frames are neither
stored nor transmitted. The camera's indicator light turns on during the
measurement. A video call that starts in the same second may have to retry.
Camera controls and format are restored after measurement. A temporary
`auto-brightness-camera.json` recovery record contains the device identity and
original controls so Core can attempt restoration after an interruption.
The settings and learned curves live in `auto-brightness.toml`. See
[XDG layout](xdg-layout.md) and [public operations](public-api.md#automatic-brightness).

## Verification and limits

Exposure response linearity and additive offset cancellation were checked on
one UVC camera. A measurement took about 0.8 seconds and restored every
control. Readings at least three seconds apart agreed within about five percent;
a camera reopened before its two second autosuspend read about 30 percent lower,
so the confirming reading waits five seconds. The measurement is uncalibrated and
camera-specific image processing, scene composition and saturation can affect
the estimate. On one HP camera the firmware mistook a dark room at fixed exposure
for a closed shutter, reported privacy and kept sending a placeholder image,
which is why a dark room is recognized under automatic exposure. The same camera
reports its closed shutter only while streaming and always reads as open when idle. A real ambient
light sensor has yet to be verified. The daemon
integration smoke script uses a fake SensorProxy on isolated session and system
buses and prevents access to DDC/CI and real backlights.
The crate's unit tests exercise the policy, curve, source calculations and
persistence independently of hardware.
