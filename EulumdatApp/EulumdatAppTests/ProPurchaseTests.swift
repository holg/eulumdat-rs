// Candelabra Pro bought, refunded and restored in Xcode's StoreKit test
// environment (Products.storekit; no App Store account, no money), through
// the app's own shop (StoreManager) and the shell that locks the paid tools'
// output: a save from a paid tool leads to the Pro screen, its Buy button
// buys, and the same save then gives the file.
//
//   xcodebuild test -project EulumdatApp/EulumdatApp.xcodeproj \
//     -scheme "Candelabra (StoreKit test)" -destination 'platform=macOS,arch=arm64'
import CandelabraUI
import StoreKit
import StoreKitTest
import XCTest

@testable import Candelabra

@MainActor
final class ProPurchaseTests: XCTestCase {
    private var session: SKTestSession!

    private let scratch = FileManager.default.temporaryDirectory
        .appendingPathComponent("candelabra-store-tests-\(UUID().uuidString)")

    override func setUp() async throws {
        session = try SKTestSession(configurationFileNamed: "Products")
        session.resetToDefaultState()
        session.disableDialogs = true
        session.clearTransactions()
        await StoreManager.shared.refreshEntitlements()
        await StoreManager.shared.loadProducts()
    }

    override func tearDown() async throws {
        session.clearTransactions()
        await StoreManager.shared.refreshEntitlements()
        try? FileManager.default.removeItem(at: scratch)
    }

    private func wait(_ what: String, _ done: @escaping () -> Bool) async {
        for _ in 0..<1000 where !done() {
            try? await Task.sleep(nanoseconds: 10_000_000)
        }
        XCTAssertTrue(done(), what)
    }

    /// Waits for what a transaction changes: true when the shop's own
    /// listener brought it within two seconds, false when the entitlements
    /// had to be read again (as the app does when a purchase or a restore ends).
    private func arrives(_ done: @escaping () -> Bool) async -> Bool {
        for _ in 0..<200 where !done() {
            try? await Task.sleep(nanoseconds: 10_000_000)
        }
        if done() { return true }
        for _ in 0..<100 where !done() {
            await StoreManager.shared.refreshEntitlements()
            try? await Task.sleep(nanoseconds: 50_000_000)
        }
        return false
    }

    private func kept() throws -> (KeptValues, () -> Void) {
        let suite = "candelabra-store-tests-\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        return (KeptValues(defaults), { defaults.removePersistentDomain(forName: suite) })
    }

    /// A sample luminaire (a copy in the test bundle: the app is sandboxed).
    private var road: URL {
        get throws {
            try XCTUnwrap(Bundle(for: ProPurchaseTests.self).url(forResource: "road_luminaire", withExtension: "ldt"))
        }
    }

    func testTheShopKnowsTheProduct() async throws {
        let shop = StoreManager.shared
        XCTAssertFalse(shop.proBought)
        XCTAssertFalse(shop.batchUnlocked)
        XCTAssertEqual(shop.proProduct?.id, "eu.trahe.eulumdat.pro2")
        XCTAssertEqual(shop.proProduct?.type, .nonConsumable)
        XCTAssertFalse(shop.proPrice.isEmpty)
        XCTAssertNotNil(shop.batchProduct)
    }

    func testASaveFromAPaidToolLeadsToProAndBuyingOpensIt() async throws {
        let (values, forget) = try kept()
        defer { forget() }
        let shop = StoreManager.shared
        let shell = AppShell(lang: "en", dark: false, kept: values, projects: scratch, menuBar: false, shop: shop)
        shop.onProChange = { [weak shell] in shell?.proChanged() }
        XCTAssertTrue(shell.open(file: try road))

        // the paid tools are marked, and open all the same
        XCTAssertEqual(shell.tools.first { $0.route == "street" }?.locked, true)
        XCTAssertEqual(shell.tools.first { $0.route == "diagrams" }?.locked, false)
        shell.go("street")
        let street = try XCTUnwrap(shell.store(for: "street"))
        await wait("the street is designed") { street.node("exports/planes_svg")?.enabled == true }

        // saving from it asks for Pro
        street.press("exports/planes_svg")
        await wait("the Pro screen is shown") { shell.route == "pro" }
        XCTAssertNil(street.exporting)
        let pro = try XCTUnwrap(shell.store(for: "pro"))
        await wait("it says what was asked") { pro.node("asked") != nil }
        await wait("the price is on the button: \(pro.node("buy")?.p.string("title") ?? "-") / \(shop.proPrice)") {
            pro.node("buy")?.p.string("title").contains(shop.proPrice) == true
        }

        // (the Buy button of the screen: the shell asks the shop)
        pro.press("buy")
        await wait("bought") { pro.node("bought") != nil }
        XCTAssertTrue(shop.proBought)
        XCTAssertTrue(shop.batchUnlocked, "Pro includes batch export")
        XCTAssertNil(pro.node("buy"))
        XCTAssertEqual(shell.tools.first { $0.route == "street" }?.locked, false)
        XCTAssertEqual(session.allTransactions().map(\.productIdentifier), ["eu.trahe.eulumdat.pro2"])

        // the same save now gives the file
        shell.go("street")
        let again = try XCTUnwrap(shell.store(for: "street"))
        await wait("ready") { again.node("exports/planes_svg")?.enabled == true }
        again.press("exports/planes_svg")
        await wait("the file is handed over") { again.exporting != nil }
        XCTAssertEqual(again.exporting?.name, "street-principal-planes.svg")
        XCTAssertEqual(shell.route, "street")
    }

    func testARefundLocksAgainAndRestoreFindsAPurchase() async throws {
        let (values, forget) = try kept()
        defer { forget() }
        let shop = StoreManager.shared
        let shell = AppShell(lang: "en", dark: false, kept: values, projects: scratch, menuBar: false, shop: shop)
        shop.onProChange = { [weak shell] in shell?.proChanged() }

        // nothing bought: restore says so
        let nothing = await shop.restorePro()
        XCTAssertNotNil(nothing)
        print("restore with nothing bought says: \(nothing ?? "-")")
        XCTAssertFalse(shop.proBought)

        // bought elsewhere (another device, Ask to Buy approved)
        final class Seen: @unchecked Sendable { var ids: [String] = [] }
        let seen = Seen()
        let listener = Task {
            for await update in Transaction.updates {
                if case .verified(let t) = update { seen.ids.append("\(t.productID) revoked=\(t.revocationDate != nil)") }
            }
        }
        defer { listener.cancel() }
        try await session.buyProduct(identifier: "eu.trahe.eulumdat.pro2")
        let byItself = await arrives { shop.proBought }
        print("the purchase arrived by itself: \(byItself); a listener started now saw: \(seen.ids)")
        // Restore finds it in any case
        let found = await shop.restorePro()
        XCTAssertNil(found)
        XCTAssertTrue(shop.proBought)
        XCTAssertEqual(shell.tools.first { $0.route == "street" }?.locked, false)

        // refunded: locked again
        let bought = try XCTUnwrap(session.allTransactions().first)
        try session.refundTransaction(identifier: bought.identifier)
        let refundByItself = await arrives { !shop.proBought }
        print("the refund arrived by itself: \(refundByItself); the listener saw: \(seen.ids)")
        if !refundByItself {
            await shop.restorePurchases()
        }
        XCTAssertFalse(shop.proBought)
        XCTAssertFalse(shop.batchUnlocked)
        XCTAssertEqual(shell.tools.first { $0.route == "street" }?.locked, true)
    }

    func testTheOlderBatchExportUnlockStaysWhatItWas() async throws {
        let shop = StoreManager.shared
        await shop.purchaseBatchExport()
        XCTAssertTrue(shop.batchUnlocked)
        XCTAssertFalse(shop.proBought, "batch export alone is not Pro")
    }
}
