obj-m := nimbus4linux_hid.o

KVERSION ?= $(shell uname -r)
KDIR ?= /lib/modules/$(KVERSION)/build

# Alcuni kernel (es. CachyOS) sono compilati con clang: usa LLVM=1 in quel caso.
ifeq ($(shell grep -c '^CONFIG_CC_IS_CLANG=y' $(KDIR)/.config 2>/dev/null),1)
LLVM ?= 1
endif

all:
	$(MAKE) LLVM=$(LLVM) -C $(KDIR) M=$(CURDIR) modules

clean:
	$(MAKE) LLVM=$(LLVM) -C $(KDIR) M=$(CURDIR) clean

.PHONY: all clean
