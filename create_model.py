import torch
import torch.nn as nn
import os

class SimpleClassifier(nn.Module):
    def __init__(self):
        super().__init__()
        self.fc = nn.Linear(512, 2)
        
    def forward(self, x):
        return self.fc(x)

model = SimpleClassifier()
model.eval()

dummy_input = torch.randn(1, 512)
torch.onnx.export(
    model,
    dummy_input,
    'c:/Users/Lady-Justice/OneDrive/Desktop/Grypht1/tiny_model.onnx',
    input_names=['features'],
    output_names=['scores'],
    dynamic_axes={'features': {0: 'batch_size'}, 'scores': {0: 'batch_size'}}
)
print('Model created successfully')
print('File size:', os.path.getsize('c:/Users/Lady-Justice/OneDrive/Desktop/Grypht1/tiny_model.onnx'))