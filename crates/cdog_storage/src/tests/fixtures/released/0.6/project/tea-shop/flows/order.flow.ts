test('creates and cancels an order', async () => {
  await step('signs in', async () => {
    const login = await send('Account/Sign in');
    expect(login.status).toBe(200);
  });

  const order = await step('orders tea', () => send('Orders/Create order'));
  expect(order.status).toBe(201);

  env.set('orderId', order.json<{ id: string }>().id);
  const cancelled = await step('cancels it', () => send('Orders/Cancel order'));
  expect(cancelled.status).toBe(204);
});
