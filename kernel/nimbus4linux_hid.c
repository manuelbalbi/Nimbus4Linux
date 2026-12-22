// SPDX-License-Identifier: BSD-3-Clause
/*
 * nimbus4linux_hid - HID driver for the SteelSeries Nimbus (MFi) controller
 *
 * Binds directly to the Nimbus so hid-generic never creates the physical
 * input device; exposes a single "Steelseries Nimbus" gamepad input device
 * instead.
 *
 * Experimental skeleton: see docs/dkms-approach.md
 */

#include <linux/hid.h>
#include <linux/input.h>
#include <linux/module.h>
#include <linux/string.h>

#define DRIVER_NAME	"nimbus4linux"

#define NIMBUS_VENDOR_ID	0x0111
#define NIMBUS_USB_VENDOR_ID	0x1038
#define NIMBUS_PRODUCT_ID	0x1420

struct nimbus_data {
	struct input_dev *input;
	bool up, down, left, right;
};

static int nimbus_map(struct hid_input *hi, struct hid_usage *usage,
		      unsigned long **bit, int *max, unsigned int type,
		      unsigned int code)
{
	hid_map_usage(hi, usage, bit, max, type, code);
	return 1;
}

static int nimbus_input_mapping(struct hid_device *hdev, struct hid_input *hi,
			       struct hid_field *field, struct hid_usage *usage,
			       unsigned long **bit, int *max)
{
	/* Buttons 1..8: A, B, X, Y, L1, R1, L2, R2 */
	if ((usage->hid & HID_USAGE_PAGE) == HID_UP_BUTTON) {
		unsigned int button = usage->hid & HID_USAGE;
		static const unsigned int map[] = {
			BTN_SOUTH, BTN_EAST, BTN_NORTH, BTN_WEST,
			BTN_TL, BTN_TR,
		};

		/* L2/R2 as real analog triggers (XInput Z/Rz). */
		if (button == 7)
			return nimbus_map(hi, usage, bit, max, EV_ABS, ABS_Z);
		if (button == 8)
			return nimbus_map(hi, usage, bit, max, EV_ABS, ABS_RZ);

		if (button >= 1 && button <= ARRAY_SIZE(map))
			return nimbus_map(hi, usage, bit, max, EV_KEY,
					  map[button - 1]);
		return 0;
	}

	if ((usage->hid & HID_USAGE_PAGE) == HID_UP_GENDESK) {
		switch (usage->hid & HID_USAGE) {
		/* d-pad: four separate fields, combined in nimbus_event() */
		case 0x90: /* Up */
		case 0x91: /* Down */
			return nimbus_map(hi, usage, bit, max, EV_ABS,
					  ABS_HAT0Y);
		case 0x92: /* Right */
		case 0x93: /* Left */
			return nimbus_map(hi, usage, bit, max, EV_ABS,
					  ABS_HAT0X);
		/* Right stick: Z/Rz must become RX/RY */
		case 0x32: /* Z */
			return nimbus_map(hi, usage, bit, max, EV_ABS, ABS_RX);
		case 0x35: /* Rz */
			return nimbus_map(hi, usage, bit, max, EV_ABS, ABS_RY);
		}
		return 0;
	}

	/* Menu button: Consumer AC Home -> BTN_START */
	if ((usage->hid & HID_USAGE_PAGE) == HID_UP_CONSUMER &&
	    (usage->hid & HID_USAGE) == 0x223)
		return nimbus_map(hi, usage, bit, max, EV_KEY, BTN_START);

	return 0;
}

static int nimbus_input_configured(struct hid_device *hdev,
				   struct hid_input *hi)
{
	struct nimbus_data *nd = hid_get_drvdata(hdev);

	hi->input->name = "Steelseries Nimbus";
	/* The d-pad fields are declared 0..255 but we report -1..1. */
	input_set_abs_params(hi->input, ABS_HAT0X, -1, 1, 0, 0);
	input_set_abs_params(hi->input, ABS_HAT0Y, -1, 1, 0, 0);
	/*
	 * Profilo "pad Xbox": Wine (Proton) classifica un device come gamepad
	 * XInput solo se ha 6 assi e almeno 10 pulsanti. Questi tasti extra
	 * non vengono mai emessi, ma completano il profilo atteso dai giochi.
	 */
	input_set_capability(hi->input, EV_KEY, BTN_SELECT);
	input_set_capability(hi->input, EV_KEY, BTN_MODE);
	input_set_capability(hi->input, EV_KEY, BTN_THUMBL);
	input_set_capability(hi->input, EV_KEY, BTN_THUMBR);
	nd->input = hi->input;
	return 0;
}

static int nimbus_event(struct hid_device *hdev, struct hid_field *field,
			struct hid_usage *usage, __s32 value)
{
	struct nimbus_data *nd = hid_get_drvdata(hdev);
	struct input_dev *input = nd->input;

	if (!input || (usage->hid & HID_USAGE_PAGE) != HID_UP_GENDESK)
		return 0;

	switch (usage->hid & HID_USAGE) {
	case 0x90: /* Up */
		nd->up = value != 0;
		break;
	case 0x91: /* Down */
		nd->down = value != 0;
		break;
	case 0x92: /* Right */
		nd->right = value != 0;
		break;
	case 0x93: /* Left */
		nd->left = value != 0;
		break;
	case 0x31: /* Y: Nimbus reports "up" as positive, evdev wants it negative */
		input_report_abs(input, ABS_Y, -value);
		input_sync(input);
		return 1;
	case 0x35: /* Rz -> RY, same inversion */
		input_report_abs(input, ABS_RY, -value);
		input_sync(input);
		return 1;
	default:
		return 0;
	}

	input_report_abs(input, ABS_HAT0X,
			 (nd->right ? 1 : 0) - (nd->left ? 1 : 0));
	input_report_abs(input, ABS_HAT0Y,
			 (nd->down ? 1 : 0) - (nd->up ? 1 : 0));
	input_sync(input);
	return 1;
}

static int nimbus_probe(struct hid_device *hdev, const struct hid_device_id *id)
{
	struct nimbus_data *nd;
	int ret;

	nd = devm_kzalloc(&hdev->dev, sizeof(*nd), GFP_KERNEL);
	if (!nd)
		return -ENOMEM;
	hid_set_drvdata(hdev, nd);

	ret = hid_parse(hdev);
	if (ret) {
		hid_err(hdev, "HID parse failed\n");
		return ret;
	}

	/*
	 * Il Nimbus via USB espone lo stesso HID del Bluetooth ma non invia
	 * report di input: aggancialo solo come hidraw, senza creare un
	 * secondo controller visibile a SDL/Steam.
	 */
	if (hdev->bus == BUS_USB) {
		ret = hid_hw_start(hdev, HID_CONNECT_HIDRAW);
		if (ret) {
			hid_err(hdev, "HID hardware start failed\n");
			return ret;
		}
		hid_info(hdev, "Nimbus4Linux: Nimbus USB nascosto (solo hidraw)\n");
		return 0;
	}

	ret = hid_hw_start(hdev, HID_CONNECT_DEFAULT);
	if (ret) {
		hid_err(hdev, "HID hardware start failed\n");
		return ret;
	}

	hid_info(hdev, "Nimbus4Linux HID driver bound\n");
	return 0;
}

static void nimbus_remove(struct hid_device *hdev)
{
	hid_hw_stop(hdev);
}

static const struct hid_device_id nimbus_devices[] = {
	{ HID_BLUETOOTH_DEVICE(NIMBUS_VENDOR_ID, NIMBUS_PRODUCT_ID) },
	{ HID_USB_DEVICE(NIMBUS_USB_VENDOR_ID, NIMBUS_PRODUCT_ID) },
	{ }
};
MODULE_DEVICE_TABLE(hid, nimbus_devices);

static struct hid_driver nimbus_driver = {
	.name = DRIVER_NAME,
	.id_table = nimbus_devices,
	.probe = nimbus_probe,
	.remove = nimbus_remove,
	.input_mapping = nimbus_input_mapping,
	.input_configured = nimbus_input_configured,
	.event = nimbus_event,
};
module_hid_driver(nimbus_driver);

/* Il progetto è BSD-3-Clause; "Dual BSD/GPL" è richiesto per usare
 * simboli GPL-only del kernel (es. hid_hw_start).
 */
MODULE_LICENSE("Dual BSD/GPL");
MODULE_AUTHOR("Manuel Balbi");
MODULE_DESCRIPTION("HID driver for the SteelSeries Nimbus controller");
