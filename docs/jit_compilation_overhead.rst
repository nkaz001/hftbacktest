JIT Compilation Overhead
========================

HftBacktest uses Numba to compile strategies. Compiling a strategy can take longer than
running a short backtest. Numba can cache numerical functions between runs, but a function
that calls native code through a pointer, such as the backtest loop below, may trigger a
``Cannot cache compiled function`` warning.

Keep the backtest loop under ``@njit`` and use ``@njit(cache=True)`` for calculations that
take ordinary inputs such as bid and ask quantities. Only the calculation is cached.
The loop still needs to compile in each new process.

Save this example in a Python file so Numba can locate its cache. The example assumes
the data files listed below are available and timestamps are in nanoseconds.

.. code-block:: python

    from numba import njit
    # May take a few seconds
    from hftbacktest import BacktestAsset, HashMapMarketDepthBacktest

    @njit(cache=True)
    def imbalance(bid_qty, ask_qty):
        total = bid_qty + ask_qty
        return (bid_qty - ask_qty) / total if total > 0 else 0.0

    @njit
    def algo(hbt, interval):
        depth = hbt.depth(0)
        steps = 0
        total = 0.0
        while hbt.elapse(interval) == 0:
            total += imbalance(depth.best_bid_qty, depth.best_ask_qty)
            steps += 1
        return total / steps if steps else 0.0

    asset = (
        BacktestAsset()
            .linear_asset(1.0)
            .data([
                'data/ethusdt_20221003.npz',
                'data/ethusdt_20221004.npz',
                'data/ethusdt_20221005.npz',
                'data/ethusdt_20221006.npz',
                'data/ethusdt_20221007.npz'
            ])
            .initial_snapshot('data/ethusdt_20221002_eod.npz')
            .no_partial_fill_exchange()
            .intp_order_latency([
                'data/latency_20221003.npz',
                'data/latency_20221004.npz',
                'data/latency_20221005.npz',
                'data/latency_20221006.npz',
                'data/latency_20221007.npz'
            ])
            .power_prob_queue_model3(3.0)
            .tick_size(0.01)
            .lot_size(0.001)
            .trading_value_fee_model(0.0002, 0.0007)
    )

    hbt = HashMapMarketDepthBacktest([asset])
    try:
        print(algo(hbt, 1_000_000_000))  # Advance one second at a time.
    finally:
        hbt.close()

