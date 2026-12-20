import Foundation
import StoreKit
import CandelabraUI

/// StoreKit 2 manager for the app's one-time purchases (non-consumables):
/// Candelabra Pro (the paid tools, per major version; it includes batch
/// export) and the older "Batch Export" unlock, which its buyers keep.
///
/// Each product is a non-consumable IAP. Once purchased, the entitlement
/// is derived from `Transaction.currentEntitlements` (Apple's source of truth),
/// so it restores automatically on any device signed into the same Apple ID.
@MainActor
final class StoreManager: ObservableObject, ProShop {
    static let shared = StoreManager()

    /// The product identifier — must match the one created in App Store Connect
    /// and in the local `Products.storekit` test file.
    static let batchExportProductID = "eu.trahe.eulumdat.batchexport"

    /// Candelabra Pro for this major version (`eulumdat_app::tier::PRO_PRODUCT`).
    static let proProductID = "eu.trahe.eulumdat.pro2"

    /// The Pro product (nil until `loadProducts()` succeeds).
    @Published private(set) var proProduct: Product?

    /// Whether Pro is bought.
    @Published private(set) var proUnlocked = false

    /// Told when Pro's state or price changed (the shell follows).
    var onProChange: (() -> Void)?

    /// The loaded product (nil until `loadProducts()` succeeds).
    @Published private(set) var batchProduct: Product?

    /// Whether the batch-export feature is unlocked.
    @Published private(set) var batchUnlocked = false

    /// A purchase or restore is in flight.
    @Published private(set) var isPurchasing = false

    /// Last user-facing error, if any.
    @Published var errorMessage: String?

    private var updatesTask: Task<Void, Never>?

    private init() {
        // Listen for transactions that arrive outside an explicit purchase call
        // (Ask-to-Buy approvals, restores, purchases on other devices).
        updatesTask = Task { [weak self] in
            for await update in Transaction.updates {
                await self?.handle(transactionResult: update)
            }
        }
        Task {
            await refreshEntitlements()
            await loadProducts()
        }
    }

    // MARK: Candelabra Pro (the shell's shop)

    var proBought: Bool { proUnlocked }
    var proPrice: String { proProduct?.displayPrice ?? "" }

    func buyPro() async -> String? {
        errorMessage = nil
        if proProduct == nil {
            await loadProducts()
        }
        guard let product = proProduct else {
            return errorMessage ?? String(localized: "Product not available yet. Try again in a moment.")
        }
        await purchase(product)
        return errorMessage
    }

    func restorePro() async -> String? {
        errorMessage = nil
        await restorePurchases()
        if proUnlocked {
            return nil
        }
        return errorMessage ?? String(localized: "No previous purchase found to restore.")
    }

    deinit { updatesTask?.cancel() }

    /// Localized price string for UI, e.g. "€50.00". Falls back to a plain "€50".
    var batchPriceText: String {
        batchProduct?.displayPrice ?? "€50"
    }

    /// Load products from the store (call on view appear).
    func loadProducts() async {
        do {
            let products = try await Product.products(for: [Self.batchExportProductID, Self.proProductID])
            batchProduct = products.first { $0.id == Self.batchExportProductID }
            proProduct = products.first { $0.id == Self.proProductID }
            onProChange?()
        } catch {
            errorMessage = String(localized: "Couldn’t load the store: \(error.localizedDescription)")
        }
    }

    /// Purchase the batch-export unlock.
    func purchaseBatchExport() async {
        guard let product = batchProduct else {
            errorMessage = String(localized: "Product not available yet. Try again in a moment.")
            return
        }
        await purchase(product)
    }

    /// Buy one product; the entitlement follows from its transaction.
    private func purchase(_ product: Product) async {
        isPurchasing = true
        defer { isPurchasing = false }
        do {
            let result = try await product.purchase()
            switch result {
            case .success(let verification):
                await handle(transactionResult: verification)
            case .userCancelled:
                break
            case .pending:
                // Ask-to-Buy / SCA — the entitlement arrives later via updates.
                errorMessage = String(localized: "Purchase pending approval.")
            @unknown default:
                break
            }
        } catch {
            errorMessage = String(localized: "Purchase failed: \(error.localizedDescription)")
        }
    }

    /// Restore purchases (App Store syncs entitlements; then re-check).
    func restorePurchases() async {
        isPurchasing = true
        defer { isPurchasing = false }
        do {
            try await AppStore.sync()
            await refreshEntitlements()
            if !batchUnlocked && !proUnlocked {
                errorMessage = String(localized: "No previous purchase found to restore.")
            }
        } catch {
            errorMessage = String(localized: "Restore failed: \(error.localizedDescription)")
        }
    }

    /// Recompute the entitlement from current entitlements.
    func refreshEntitlements() async {
        var batch = false
        var pro = false
        for await entitlement in Transaction.currentEntitlements {
            if case .verified(let transaction) = entitlement, transaction.revocationDate == nil {
                if transaction.productID == Self.batchExportProductID {
                    batch = true
                }
                if transaction.productID == Self.proProductID {
                    pro = true
                }
            }
        }
        set(batch: batch, pro: pro)
    }

    /// Pro includes batch export; the batch unlock alone stays what it was.
    private func set(batch: Bool, pro: Bool) {
        let changed = pro != proUnlocked
        proUnlocked = pro
        batchUnlocked = batch || pro
        if changed {
            onProChange?()
        }
    }

    /// Apply a verified transaction and finish it.
    private func handle(transactionResult: VerificationResult<Transaction>) async {
        guard case .verified(let transaction) = transactionResult else {
            // StoreKit couldn't verify the transaction signature — ignore it.
            errorMessage = String(localized: "Could not verify the purchase.")
            return
        }
        await transaction.finish()
        // (a refund or a purchase: what is owned now)
        await refreshEntitlements()
    }
}
