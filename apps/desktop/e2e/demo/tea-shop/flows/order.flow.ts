test('orders and cancels', async () => {
  await step('signs in', async () => {
    const login = await send('Account/Sign in');
    expect(login.status).toBe(200);
  });

  await step('orders tea', async () => {
    const order = await send('Orders/Create order');
    expect(order.status).toBe(201);
    env.set('orderId', order.json<{ id: string }>().id);
  });

  await step('cancels the order', async () => {
    const cancelled = await send('Orders/Cancel order');
    expect(cancelled.status).toBe(204);
  });
});
