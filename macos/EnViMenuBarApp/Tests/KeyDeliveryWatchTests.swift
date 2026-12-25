// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Foundation

@main
enum Runner {
    static func main() {
        var failures = 0
        func check(_ name: String, _ got: KeyDeliveryWatch.Verdict, _ want: KeyDeliveryWatch.Verdict) {
            if got != want {
                failures += 1
                print("FAIL \(name): got \(got), want \(want)")
            }
        }
        var watch = KeyDeliveryWatch()
        check("lan dau chi ghi moc", watch.check(system: 900, seen: 0, secureOwner: nil), .fine)
        check("go binh thuong", watch.check(system: 930, seen: 30, secureOwner: nil), .fine)
        check("khong go", watch.check(system: 930, seen: 30, secureOwner: nil), .fine)
        check("app khac bom mot phim", watch.check(system: 931, seen: 30, secureOwner: nil), .fine)
        check("phim khong toi", watch.check(system: 950, seen: 30, secureOwner: nil), .reconnect(rebuild: false))
        check("van khong toi", watch.check(system: 970, seen: 30, secureOwner: nil), .reconnect(rebuild: true))
        check("noi lai duoc", watch.check(system: 980, seen: 40, secureOwner: nil), .fine)
        check("go mat khau ngan", watch.check(system: 990, seen: 40, secureOwner: 7), .heldBy(7, warn: false))
        check("con giu", watch.check(system: 999, seen: 40, secureOwner: 7), .heldBy(7, warn: false))
        check("giu qua lau", watch.check(system: 1010, seen: 40, secureOwner: 7), .heldBy(7, warn: true))
        check("ngung go van bao", watch.check(system: 1010, seen: 40, secureOwner: 7), .heldBy(7, warn: true))
        check("da tha", watch.check(system: 1010, seen: 40, secureOwner: nil), .fine)
        // 25/12/2026: khóa bám theo mọi app sau khi app bật nó đã ra sau.
        var leak = KeyDeliveryWatch()
        func lock(_ name: String, _ got: KeyDeliveryWatch.LockChange, _ want: KeyDeliveryWatch.LockChange, _ starter: pid_t?) {
            if got != want || leak.lockStarter != starter {
                failures += 1
                print("FAIL \(name): got \(got) \(String(describing: leak.lockStarter))")
            }
        }
        lock("khoa bat", leak.noteLock(isOn: true, front: 5), .began, 5)
        lock("sang app khac van nho app dau", leak.noteLock(isOn: true, front: 8), .none, 5)
        _ = leak.check(system: 10, seen: 1, secureOwner: 5)
        check("khoa lot ra app khac bao ngay", leak.check(system: 20, seen: 1, secureOwner: 5, isLeaked: true), .heldBy(5, warn: true))
        lock("khoa nha", leak.noteLock(isOn: false, front: 8), .ended, nil)
        lock("van nha", leak.noteLock(isOn: false, front: 8), .none, nil)
        var wrapped = KeyDeliveryWatch()
        _ = wrapped.check(system: .max, seen: 5, secureOwner: nil)
        check("bo dem quay vong", wrapped.check(system: 9, seen: 5, secureOwner: nil), .reconnect(rebuild: false))
        print(failures == 0 ? "DELIVERY_OK" : "DELIVERY_FAILED \(failures)")
        exit(failures == 0 ? 0 : 1)
    }
}
